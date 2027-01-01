import hmac
import socket
import struct
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch

import pytest
import live_editor
import workbench
from workbench_controller import Controller
from workbench_history import History

SOURCE = b'[kirby.x.custom]\nstart_delay=0\nactions="wait:1"\n'
PATH = '/ultimate/kirby_assist/fighters/kirby.toml'


def serve(peer, corrupt=False):
    with peer:
        peer.settimeout(3)
        peer.sendall(bytes(range(16)))
        nonce = bytes(range(16)) + live_editor.receive(peer, 16)
        for seq, expected in enumerate([b'\0', b'\1kirby', b'\2' + SOURCE.replace(b'wait:1', b'wait:2')]):
            length, = struct.unpack('<I', live_editor.receive(peer, 4))
            body = live_editor.receive(peer, length)
            assert body == expected
            def mac(direction, message):
                return hmac.digest(bytes(range(6)), b'KLE1' + nonce + direction + seq.to_bytes(8, 'little') + message, 'sha256')
            assert live_editor.receive(peer, 32) == mac(b'C', body)
            reply = b'\0' + (SOURCE if seq == 1 else b'')
            peer.sendall(struct.pack('<I', len(reply)) + reply)
            peer.sendall(bytes(32) if corrupt else mac(b'S', reply))
            if corrupt:
                return


@pytest.mark.parametrize('corrupt', [True, False])
def test_authenticated_live_round_trip_and_invalid_ack(tmp_path, corrupt):
    app = workbench.Workbench(History(tmp_path))
    ctrl = Controller(app)
    peer, client = socket.socketpair()
    with ThreadPoolExecutor() as pool, patch('live_editor.socket.create_connection', return_value=client), \
            patch('live_editor.require_direct_lan_route'):
        server = pool.submit(serve, peer, corrupt)
        try:
            def connect():
                return app.lan.perform('connect', host='192.168.1.12', token='050403020100')
            if corrupt:
                with pytest.raises(RuntimeError, match='Pairing failed'):
                    connect()
                assert not app.lan.state()['connected']
            else:
                paired = connect()
                data = ctrl.perform(dict(action='editor-load', editor_endpoint='live', editor_file=PATH,
                                         live_session=paired['session']))
                assert data['draft'].encode() == SOURCE and not data['requires_ready']
                preview = ctrl.perform(dict(action='editor-preview', fighter='kirby', load_id=data['load_id'],
                                            text=data['draft'].replace('wait:1', 'wait:2')))
                submit = dict(action='editor-commit', load_id=data['load_id'], plan_id=preview['plan_id'])
                with pytest.raises(ValueError, match='Confirm'):
                    ctrl.perform(submit)
                assert ctrl.perform(dict(submit, confirmed=True))['reloaded']
                assert '050403020100' not in str(app.history.rows())
                app.lan.disconnect()
                with pytest.raises(ValueError):
                    app.lan.endpoint(PATH, paired['session'])
            server.result(timeout=3)
        finally:
            app.lan.disconnect()


def test_presets_are_local_scoped_and_never_replace_an_existing_file(tmp_path):
    editor = live_editor.LiveEditor(tmp_path)
    with patch('live_editor.socket.create_connection', side_effect=AssertionError):
        editor.perform('preset-save', fighter='kirby', name='One', text=SOURCE.decode())
        editor.perform('preset-rename', fighter='kirby', name='One', new_name='Two')
        assert editor.perform('preset-load', fighter='kirby', name='Two')['text'] == SOURCE.decode()
        assert not editor.perform('preset-list', fighter='mario')['presets']
        with pytest.raises(FileExistsError):
            editor.perform('preset-save', fighter='kirby', name='Two', text=SOURCE.decode())
        with pytest.raises(ValueError):
            editor.perform('preset-load', fighter='kirby', name='../Two')


def test_group_upload_never_selects_ftp(tmp_path):
    app = workbench.Workbench(History(tmp_path))
    app.servers.status = {'switch': 'Ready', 'ftp-desk': 'Configured (FTP)'}
    app.servers.devices['switch'] = object()
    app.servers.ftp['ftp-desk'] = object()
    assert app.targets() == ['switch']
    assert app.targets('ftp-desk') == ['ftp-desk']


def test_python_client_and_rust_editor_protocol_over_loopback(tmp_path):
    import subprocess
    from pathlib import Path
    root = Path(__file__).resolve().parents[3]
    source = (root / 'crates/kirby_assist/src/live/live_editor.rs').read_text()
    peer = source[source.index('struct Peer {'):source.index('fn listen(')]
    (tmp_path / 'Cargo.toml').write_text('''[package]
name = "editor_loopback"
version = "0.1.0"
edition = "2021"
[dependencies]
hmac = "0.12"
sha2 = "0.10"
''')
    (tmp_path / 'src').mkdir()
    (tmp_path / 'src/main.rs').write_text('''
use std::{thread, time::{Duration,Instant}, io::{self, Read, Write, ErrorKind},
    sync::{OnceLock, atomic::{AtomicBool,AtomicU64,Ordering::{Acquire,Release}}}};
use hmac::{Hmac,Mac};
use sha2::Sha256;
type Socket = std::net::TcpStream;
const LIMIT:usize=524288;
static EPOCH:AtomicU64=AtomicU64::new(1);
static PAIRED:AtomicBool=AtomicBool::new(false);
static PROFILES:OnceLock<VecProfile>=OnceLock::new();
struct Profile { name:&'static str, fighter_kind:i32 }
struct VecProfile;
impl VecProfile {fn all_profiles(&self)->impl Iterator<Item=Profile> { [Profile{name:"kirby",fighter_kind:6}].into_iter() }}
fn random(buf:&mut [u8])->io::Result<()> { buf.fill(41); Ok(()) }
mod settings_menu {
    pub fn live_load(_:i32)->Result<String,String>{Ok("initial".into())}
    pub fn live_save(kind:i32,old:&str,new:&str)->Result<(),String>{
        if new=="invalid" {return Err("rejected".into())}
        assert_eq!(kind,6); assert_eq!(old,"initial"); assert_eq!(new,"accepted"); Ok(())
    }
}
''' + peer + '''
fn main(){
    PROFILES.get_or_init(||VecProfile);
    let server=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    println!("{}",server.local_addr().unwrap().port());
    for _ in 0..2 {
        let (socket,_)=server.accept().unwrap();
        socket.set_nonblocking(true).unwrap();
        let session=Peer{socket,epoch:1,key:[0,1,2,3,4,5],nonce:[0;32],sequence:0};
        let _=session.serve();
    }
}
''')
    subprocess.run(['cargo', '+stable', 'build', '--offline', '--quiet', '--target-dir', tmp_path / 'target'], cwd=tmp_path, check=True, timeout=60)
    native = subprocess.Popen([tmp_path / 'target/debug/editor_loopback'], stdout=subprocess.PIPE, text=True)
    editor = live_editor.LiveEditor(tmp_path)
    try:
        port = int(native.stdout.readline())
        create = socket.create_connection
        with patch('live_editor.require_direct_lan_route'), patch('live_editor.socket.create_connection',
                side_effect=lambda addr, timeout: create(('127.0.0.1', port), timeout)):
            with pytest.raises(RuntimeError, match='Pairing failed'):
                editor.perform('connect', host='192.168.1.5', token='000000000000')
            session = editor.perform('connect', host='192.168.1.5', token='050403020100')['session']
            document = editor.endpoint(PATH, session)
            assert document.read() == b'initial'
            with pytest.raises(ValueError, match='rejected'):
                document.save(b'invalid')
            document.save(b'accepted')
            editor.disconnect()
            assert native.wait(3) == 0
    finally:
        editor.disconnect()
        if native.poll() is None:
            native.terminate()
            native.wait()
