//! Use the socket service already initialized by Skyline. Never initialize or
//! finalize a second pool in the game process. Only this worker owns these fds.
use nnsdk::nn::socket;
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr};

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    returned: i16,
}
extern "C" {
    #[link_name = "_ZN2nn6socket4RecvEiPvmi"]
    fn recv(fd: i32, buffer: *mut u8, len: u64, flags: i32) -> i64;
    #[link_name = "_ZN2nn6socket5CloseEi"]
    fn close(fd: i32) -> i32;
    #[link_name = "_ZN2nn6socket4PollEPNS0_6PollFdEmi"]
    fn poll(fds: *mut PollFd, count: u64, timeout: i32) -> i32;
}

pub struct Socket(i32);
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe {
            close(self.0);
        }
    }
}

fn checked(result: i32, operation: &str) -> io::Result<i32> {
    if result >= 0 {
        return Ok(result);
    }
    let code = unsafe { socket::GetLastError() };
    match code {
        11 | 35 => Err(ErrorKind::WouldBlock.into()),
        4 => Err(ErrorKind::Interrupted.into()),
        _ => Err(io::Error::other(format!("{operation}: nn::socket {code}"))),
    }
}

impl Socket {
    pub fn bind(port: u16) -> io::Result<Self> {
        let addr = socket::SockAddrIn {
            sin_len: 16,
            sin_family: 2,
            sin_port: port.to_be(),
            sin_addr: [0; 4],
            padding: 0,
        };
        unsafe {
            let fd = Self(checked(socket::Socket(2, 1, 0), "socket")?);
            let reuse = 1i32.to_ne_bytes();
            socket::SetSockOpt(fd.0, 0xffff, 4, reuse.as_ptr(), 4);
            checked(
                socket::Bind(fd.0, std::ptr::addr_of!(addr).cast(), 16) as i32,
                "bind",
            )?;
            checked(socket::Listen(fd.0, 1) as i32, "listen")?;
            Ok(fd)
        }
    }
    fn readable(&self) -> io::Result<bool> {
        let mut item = PollFd {
            fd: self.0,
            events: 1,
            returned: 0,
        };
        Ok(checked(unsafe { poll(&mut item, 1, 0) }, "poll")? != 0)
    }
    pub fn accept(&self) -> io::Result<(Self, SocketAddr)> {
        if !self.readable()? {
            return Err(ErrorKind::WouldBlock.into());
        }
        let mut addr = socket::SockAddrIn {
            sin_len: 0,
            sin_family: 0,
            sin_port: 0,
            sin_addr: [0; 4],
            padding: 0,
        };
        let mut len = 16;
        let client = Self(checked(
            unsafe { socket::Accept(self.0, std::ptr::addr_of_mut!(addr).cast(), &mut len) } as i32,
            "accept",
        )?);
        if len != 16 || addr.sin_family != 2 {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok((
            client,
            SocketAddr::from((Ipv4Addr::from(addr.sin_addr), u16::from_be(addr.sin_port))),
        ))
    }
    pub fn disconnected(&self) -> io::Result<bool> {
        self.readable()
    }
    pub fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        let count = unsafe { recv(self.0, data.as_mut_ptr(), data.len() as u64, 0x80) };
        checked(count as i32, "recv").map(|n| n as usize)
    }
    pub fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        const MSG_DONTWAIT: i32 = 0x80;
        let sent = unsafe { socket::Send(self.0, data.as_ptr(), data.len() as u64, MSG_DONTWAIT) };
        checked(sent as i32, "send").map(|n| n as usize)
    }
}
