//! Always-running, bounded UDP worker. No game memory, status, or fighter APIs.
use crate::configuration::{
    TransportConfiguration, COMPUTER_RECEIVE_PORT_NUMBER, SWITCH_RECEIVE_PORT_NUMBER,
};
use crate::observation::{FIGHTER_OBSERVATIONS, OBSERVATION_MAXIMUM_AGE};
use crate::protocol::{
    DiagnosticDatagram, COMPUTER_SENDER_ROLE, DATAGRAM_LENGTH_BYTES, SWITCH_SENDER_ROLE,
};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// A desktop must keep sending to retain its address; stale peers are automatically forgotten.
/// Beginner explanation: restarting the dashboard can reclaim the connection after three seconds.
const COMPUTER_CONNECTION_LEASE: Duration = Duration::from_secs(3);
/// Limits receive work per iteration even if a computer floods the socket.
/// Beginner explanation: network traffic cannot make one worker iteration run forever.
const MAXIMUM_RECEIVES_PER_ITERATION: usize = 64;
/// Fixed history used only to match timing acknowledgements, never to retransmit.
/// Beginner explanation: old timing samples are replaced instead of growing memory forever.
const TIMING_HISTORY_CAPACITY: usize = 1024;
/// Ensures Skyline initialization starts only one transport thread.
static TRANSPORT_WORKER_STARTED: AtomicBool = AtomicBool::new(false);
/// Latest small status snapshot; rendering uses try_lock and never waits for networking.
pub static CONNECTION_METRICS: Mutex<ConnectionMetrics> = Mutex::new(ConnectionMetrics::empty());

/// Values safe to display without consulting game state.
/// Beginner explanation: this is the network dashboard's scoreboard, not the game's scoreboard.
#[derive(Clone, Debug)]
pub struct ConnectionMetrics {
    /// Messages accepted by the local socket; not proof of delivery to the computer.
    pub successfully_sent_packet_count: u64,
    /// Valid computer messages received by this worker session.
    pub accepted_received_packet_count: u64,
    /// Sequence skips observed on arrival; reordering means this is not confirmed loss.
    pub observed_sequence_gap_count: u64,
    /// Valid messages arriving with an already-observed or older sequence number.
    pub reordered_or_duplicate_packet_count: u64,
    /// Malformed messages or messages from an unapproved address/mailbox.
    pub rejected_packet_count: u64,
    /// Configured send-rate target, rather than a measured achieved rate.
    pub outgoing_packets_per_second: u32,
    /// Most recent demonstration number received; never applied to the game.
    pub incoming_example_application_value: u64,
    /// Latest matched echo delay using only this Switch's monotonic clock.
    pub latest_round_trip_milliseconds: Option<f64>,
    /// Absolute difference between successive matched round-trip measurements.
    pub latest_jitter_milliseconds: Option<f64>,
    /// Local receive time used for the stale indicator and computer lease.
    pub last_received_packet_instant: Option<Instant>,
    /// Leased destination for outgoing data, or none while waiting for a computer.
    pub active_computer_address: Option<SocketAddr>,
    /// Actual primary interface IPv4, not the wildcard socket bind address.
    /// Beginner explanation: enter this Switch address in the desktop connection form.
    pub switch_local_ipv4_address: Option<Ipv4Addr>,
    /// Short actionable state/error text shown without writing SD logs.
    pub worker_status_message: String,
}

impl ConnectionMetrics {
    /// Allocates no network resources; suitable for a static status slot.
    /// Beginner explanation: the overlay can exist before the network is ready.
    pub const fn empty() -> Self {
        Self {
            successfully_sent_packet_count: 0,
            accepted_received_packet_count: 0,
            observed_sequence_gap_count: 0,
            reordered_or_duplicate_packet_count: 0,
            rejected_packet_count: 0,
            outgoing_packets_per_second: 100,
            incoming_example_application_value: 0,
            latest_round_trip_milliseconds: None,
            latest_jitter_milliseconds: None,
            last_received_packet_instant: None,
            active_computer_address: None,
            switch_local_ipv4_address: None,
            worker_status_message: String::new(),
        }
    }
}

/// Worker-owned state isolates peer leases, clocks, and timing history from rendering.
/// Beginner explanation: only the network thread changes these connection details.
pub struct TransportWorker {
    configuration: TransportConfiguration,
    startup_instant: Instant,
    next_outgoing_packet_instant: Instant,
    sender_session_identifier: u64,
    next_outgoing_sequence_number: u64,
    active_computer_session_identifier: u64,
    latest_computer_sequence_number: u64,
    latest_computer_timestamp_microseconds: u64,
    outstanding_timing_samples: [Option<(u64, u64)>; TIMING_HISTORY_CAPACITY],
    /// Per-entry sample clocks prevent sending the same observation repeatedly.
    last_sent_observation_instants: [Option<Instant>; 8],
    pub metrics: ConnectionMetrics,
    /// Disabled in production; lets host tests exercise genuine UDP over loopback.
    #[cfg(test)]
    pub allow_loopback_test_peer: bool,
}

impl TransportWorker {
    /// Initializes a fresh session without binding or blocking a socket.
    /// Beginner explanation: a restart creates a new identity so old packets are distinguishable.
    pub fn new(configuration: TransportConfiguration) -> Self {
        let startup_instant = Instant::now();
        let sender_session_identifier = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |timestamp| (timestamp.as_nanos() as u64).max(1));
        let mut metrics = ConnectionMetrics::empty();
        metrics.outgoing_packets_per_second = configuration.outgoing_packets_per_second;
        metrics.worker_status_message = "Listening; waiting for desktop heartbeat".into();
        Self {
            configuration,
            startup_instant,
            next_outgoing_packet_instant: startup_instant,
            sender_session_identifier,
            next_outgoing_sequence_number: 1,
            active_computer_session_identifier: 0,
            latest_computer_sequence_number: 0,
            latest_computer_timestamp_microseconds: 0,
            outstanding_timing_samples: [None; TIMING_HISTORY_CAPACITY],
            last_sent_observation_instants: [None; 8],
            metrics,
            #[cfg(test)]
            allow_loopback_test_peer: false,
        }
    }

    /// Clears peer-specific measurements while preserving this process's packet totals.
    /// Beginner explanation: another dashboard must not inherit the previous dashboard's delay samples.
    fn reset_computer_session(&mut self) {
        self.latest_computer_sequence_number = 0;
        self.latest_computer_timestamp_microseconds = 0;
        self.outstanding_timing_samples.fill(None);
        self.last_sent_observation_instants.fill(None);
        self.metrics.latest_round_trip_milliseconds = None;
        self.metrics.latest_jitter_milliseconds = None;
    }

    /// Validates direction/address/lease before accepting harmless diagnostic data.
    /// Beginner explanation: only one local computer using the expected mailbox can claim the stream.
    fn receive_computer_datagram(
        &mut self,
        received_bytes: &[u8],
        computer_address: SocketAddr,
        received_instant: Instant,
    ) {
        let SocketAddr::V4(computer_ipv4_address) = computer_address else {
            self.metrics.rejected_packet_count += 1;
            return;
        };
        let permitted_address = computer_ipv4_address.ip().is_private();
        #[cfg(test)]
        let permitted_address = permitted_address
            || self.allow_loopback_test_peer && computer_ipv4_address.ip().is_loopback();
        if !permitted_address
            || computer_address.port() != COMPUTER_RECEIVE_PORT_NUMBER
            || self
                .metrics
                .active_computer_address
                .is_some_and(|current_address| current_address != computer_address)
        {
            self.metrics.rejected_packet_count += 1;
            return;
        }
        let Some(computer_datagram) =
            DiagnosticDatagram::decode(received_bytes, COMPUTER_SENDER_ROLE)
        else {
            self.metrics.rejected_packet_count += 1;
            return;
        };
        if self.active_computer_session_identifier != computer_datagram.sender_session_identifier {
            self.reset_computer_session();
            self.active_computer_session_identifier = computer_datagram.sender_session_identifier;
        }
        self.metrics.active_computer_address = Some(computer_address);
        self.metrics.last_received_packet_instant = Some(received_instant);
        self.metrics.accepted_received_packet_count += 1;
        self.metrics.worker_status_message = "Streaming both directions".into();
        if computer_datagram.sender_packet_sequence_number <= self.latest_computer_sequence_number {
            self.metrics.reordered_or_duplicate_packet_count += 1;
            return;
        }
        if self.latest_computer_sequence_number != 0 {
            self.metrics.observed_sequence_gap_count += computer_datagram
                .sender_packet_sequence_number
                - self.latest_computer_sequence_number
                - 1;
        }
        self.latest_computer_sequence_number = computer_datagram.sender_packet_sequence_number;
        self.latest_computer_timestamp_microseconds =
            computer_datagram.sender_monotonic_timestamp_microseconds;
        self.metrics.incoming_example_application_value =
            computer_datagram.example_application_value;
        let acknowledged_sequence_number =
            computer_datagram.acknowledged_peer_packet_sequence_number;
        let timing_history_index =
            (acknowledged_sequence_number % TIMING_HISTORY_CAPACITY as u64) as usize;
        if let Some((stored_sequence_number, stored_timestamp_microseconds)) =
            self.outstanding_timing_samples[timing_history_index]
        {
            if stored_sequence_number == acknowledged_sequence_number
                && stored_timestamp_microseconds
                    == computer_datagram.echoed_peer_monotonic_timestamp_microseconds
            {
                self.outstanding_timing_samples[timing_history_index] = None;
                let elapsed_microseconds = self
                    .startup_instant
                    .elapsed()
                    .as_micros()
                    .min(u64::MAX as u128) as u64;
                if elapsed_microseconds >= stored_timestamp_microseconds {
                    let round_trip_milliseconds =
                        (elapsed_microseconds - stored_timestamp_microseconds) as f64 / 1000.0;
                    self.metrics.latest_jitter_milliseconds = self
                        .metrics
                        .latest_round_trip_milliseconds
                        .map(|previous_delay| (previous_delay - round_trip_milliseconds).abs());
                    self.metrics.latest_round_trip_milliseconds = Some(round_trip_milliseconds);
                }
            }
        }
    }

    /// Copies the bounded callback cache before socket work; never sends expired observations.
    fn send_fighter_observations(
        &mut self,
        socket: &UdpSocket,
        address: SocketAddr,
    ) -> io::Result<()> {
        let observations = match FIGHTER_OBSERVATIONS.try_lock() {
            Ok(observations) => *observations,
            Err(_) => return Ok(()),
        };
        for (entry, sample) in observations.into_iter().enumerate() {
            let Some(sample) = sample else { continue };
            let age = sample.sampled_instant.elapsed();
            if age > OBSERVATION_MAXIMUM_AGE
                || self.last_sent_observation_instants[entry] == Some(sample.sampled_instant)
            {
                continue;
            }
            let bytes = crate::protocol::encode_fighter_observation(
                sample.observation,
                self.sender_session_identifier,
                sample.sample_sequence_number,
                age.as_micros() as u64,
            );
            match switch_socket_result(socket.send_to(&bytes, address)) {
                Ok(length) if length == bytes.len() => {
                    self.last_sent_observation_instants[entry] = Some(sample.sampled_instant);
                }
                Ok(_) => return Err(io::ErrorKind::WriteZero.into()),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Pumps bounded receives and scheduled diagnostics plus fresh observations; never waits for replies.
    /// Beginner explanation: each side keeps talking independently instead of taking turns.
    pub fn pump(&mut self, transport_socket: &UdpSocket) -> io::Result<()> {
        let current_instant = Instant::now();
        if self
            .metrics
            .last_received_packet_instant
            .is_some_and(|last_received| {
                current_instant.duration_since(last_received) >= COMPUTER_CONNECTION_LEASE
            })
        {
            self.metrics.active_computer_address = None;
            self.metrics.last_received_packet_instant = None;
            self.active_computer_session_identifier = 0;
            self.reset_computer_session();
            self.metrics.worker_status_message = "Desktop stale; waiting for new heartbeat".into();
        }
        let mut received_datagram_buffer = [0u8; DATAGRAM_LENGTH_BYTES + 1];
        for _ in 0..MAXIMUM_RECEIVES_PER_ITERATION {
            match switch_socket_result(transport_socket.recv_from(&mut received_datagram_buffer)) {
                Ok((received_length, computer_address)) => self.receive_computer_datagram(
                    &received_datagram_buffer[..received_length],
                    computer_address,
                    Instant::now(),
                ),
                Err(socket_error) if socket_error.kind() == io::ErrorKind::WouldBlock => break,
                Err(socket_error) if socket_error.kind() == io::ErrorKind::Interrupted => continue,
                Err(socket_error) => return Err(socket_error),
            }
        }
        if current_instant >= self.next_outgoing_packet_instant {
            // Do not replay a backlog after suspension; send fresh data only.
            self.next_outgoing_packet_instant =
                current_instant + self.configuration.outgoing_packet_interval();
            if let Some(computer_address) = self.metrics.active_computer_address {
                let outgoing_timestamp_microseconds =
                    self.startup_instant
                        .elapsed()
                        .as_micros()
                        .min(u64::MAX as u128) as u64;
                let outgoing_datagram = DiagnosticDatagram {
                    sender_session_identifier: self.sender_session_identifier,
                    sender_packet_sequence_number: self.next_outgoing_sequence_number,
                    sender_monotonic_timestamp_microseconds: outgoing_timestamp_microseconds,
                    acknowledged_peer_packet_sequence_number: self.latest_computer_sequence_number,
                    echoed_peer_monotonic_timestamp_microseconds: self
                        .latest_computer_timestamp_microseconds,
                    sender_received_packet_count: self.metrics.accepted_received_packet_count,
                    example_application_value: self.configuration.example_application_value,
                }
                .encode(SWITCH_SENDER_ROLE);
                match switch_socket_result(
                    transport_socket.send_to(&outgoing_datagram, computer_address),
                ) {
                    Ok(sent_length) if sent_length == DATAGRAM_LENGTH_BYTES => {
                        self.metrics.successfully_sent_packet_count += 1;
                        let history_index = (self.next_outgoing_sequence_number
                            % TIMING_HISTORY_CAPACITY as u64)
                            as usize;
                        self.outstanding_timing_samples[history_index] = Some((
                            self.next_outgoing_sequence_number,
                            outgoing_timestamp_microseconds,
                        ));
                        self.next_outgoing_sequence_number =
                            self.next_outgoing_sequence_number.wrapping_add(1).max(1);
                        // Always-on context heartbeat reports missing native samples explicitly.
                        let context = crate::observation::GAME_CONTEXT_OBSERVATION
                            .try_lock()
                            .ok()
                            .and_then(|context| *context)
                            .filter(|sample| {
                                sample.sampled_instant.elapsed() <= OBSERVATION_MAXIMUM_AGE
                            });
                        let context_bytes = crate::protocol::encode_game_context(
                            self.sender_session_identifier,
                            self.next_outgoing_sequence_number.wrapping_sub(1).max(1),
                            context,
                        );
                        match switch_socket_result(
                            transport_socket.send_to(&context_bytes, computer_address),
                        ) {
                            Ok(length) if length == context_bytes.len() => {}
                            Ok(_) => return Err(io::ErrorKind::WriteZero.into()),
                            Err(error)
                                if matches!(
                                    error.kind(),
                                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                                ) => {}
                            Err(error) => return Err(error),
                        }
                        self.send_fighter_observations(transport_socket, computer_address)?;
                    }
                    Ok(_) => return Err(io::ErrorKind::WriteZero.into()),
                    Err(socket_error)
                        if matches!(
                            socket_error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(socket_error) => return Err(socket_error),
                }
            }
        }
        Ok(())
    }
}

/// Restores Switch errno classification omitted by Switch std's socket wrappers.
/// Beginner explanation: an empty nonblocking mailbox is normal, not a broken connection.
fn switch_socket_result<ResultValue>(
    socket_result: io::Result<ResultValue>,
) -> io::Result<ResultValue> {
    socket_result.map_err(|socket_error| {
        #[cfg(target_os = "switch")]
        {
            let native_error_number = unsafe { nnsdk::nn::socket::GetLastError() } as i32;
            if native_error_number != 0 {
                let error_kind = match native_error_number {
                    4 => io::ErrorKind::Interrupted,
                    11 => io::ErrorKind::WouldBlock,
                    110 => io::ErrorKind::TimedOut,
                    111 => io::ErrorKind::ConnectionRefused,
                    _ => io::ErrorKind::Other,
                };
                return io::Error::new(
                    error_kind,
                    format!("Switch socket errno {native_error_number}"),
                );
            }
        }
        socket_error
    })
}

/// Binds the constant Switch port with nonblocking reads and local-network-only TTL.
/// Beginner explanation: we open one mailbox and avoid routing messages beyond the LAN.
pub fn open_transport_socket() -> io::Result<UdpSocket> {
    let transport_socket = switch_socket_result(UdpSocket::bind((
        Ipv4Addr::UNSPECIFIED,
        SWITCH_RECEIVE_PORT_NUMBER,
    )))?;
    switch_socket_result(transport_socket.set_ttl(1))?;
    switch_socket_result(transport_socket.set_nonblocking(true))?;
    Ok(transport_socket)
}

/// Reads the primary interface address without opening sockets or requesting a connection.
/// Beginner explanation: ask the OS for this console's address, even before a desktop connects.
fn current_switch_local_ipv4_address() -> Option<Ipv4Addr> {
    #[cfg(target_os = "switch")]
    {
        let mut native_ipv4_storage = 0u64;
        let address_result =
            unsafe { nnsdk::nn::nifm::GetCurrentPrimaryIpAddress(&mut native_ipv4_storage) };
        if address_result != 0 {
            return None;
        }
        let address_bytes = native_ipv4_storage.to_ne_bytes();
        let local_ipv4_address = Ipv4Addr::new(
            address_bytes[0],
            address_bytes[1],
            address_bytes[2],
            address_bytes[3],
        );
        return (!local_ipv4_address.is_unspecified()).then_some(local_ipv4_address);
    }
    #[cfg(not(target_os = "switch"))]
    None
}

/// Starts a supervisor that retries binding/runtime errors without any gameplay callback.
/// Beginner explanation: losing Wi-Fi does not require opening a menu to restart networking.
pub fn start(configuration: TransportConfiguration, startup_configuration_warning: Option<String>) {
    if TRANSPORT_WORKER_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Err(thread_error) = std::thread::Builder::new()
        .name("autosmash-udp".into())
        .stack_size(256 * 1024)
        .spawn(move || loop {
            let socket_result = open_transport_socket();
            let worker_result: io::Result<()> = socket_result.and_then(|transport_socket| {
                let mut transport_worker = TransportWorker::new(configuration);
                let mut next_metrics_publication = Instant::now();
                let mut next_local_address_refresh = Instant::now();
                loop {
                    if Instant::now() >= next_local_address_refresh {
                        transport_worker.metrics.switch_local_ipv4_address =
                            current_switch_local_ipv4_address();
                        next_local_address_refresh = Instant::now() + Duration::from_secs(1);
                    }
                    transport_worker.pump(&transport_socket)?;
                    if Instant::now() >= next_metrics_publication {
                        if let Ok(mut shared_metrics) = CONNECTION_METRICS.try_lock() {
                            *shared_metrics = transport_worker.metrics.clone();
                            if let Some(warning) = startup_configuration_warning.as_ref() {
                                shared_metrics
                                    .worker_status_message
                                    .push_str(&format!("; settings fallback: {warning}"));
                            }
                        }
                        next_metrics_publication = Instant::now() + Duration::from_millis(100);
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            });
            if let Err(socket_error) = worker_result {
                if let Ok(mut shared_metrics) = CONNECTION_METRICS.lock() {
                    shared_metrics.active_computer_address = None;
                    shared_metrics.switch_local_ipv4_address = current_switch_local_ipv4_address();
                    shared_metrics.last_received_packet_instant = None;
                    shared_metrics.worker_status_message =
                        format!("Retrying network in 1 second: {socket_error}");
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        })
    {
        TRANSPORT_WORKER_STARTED.store(false, Ordering::Release);
        if let Ok(mut shared_metrics) = CONNECTION_METRICS.lock() {
            shared_metrics.worker_status_message =
                format!("Worker could not start: {thread_error}; restart Smash");
        }
    }
}
