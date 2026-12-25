// audited: 2026-12-24
// TCP, UDP and Unix sockets round-trip through `execute_scheduled`, which
// services the I/O a fiber parks on.
//
// docs/io.md
// tests/integration/overview.md

use elle::runtime::Runtime;
use elle::{compile_file, Value};

/// Evaluate Elle source with `execute_scheduled` so SIG_IO is handled.
fn eval_scheduled(input: &str) -> Result<Value, String> {
    let mut rt = setup_scheduled();
    run_scheduled(input, &mut rt)
}

/// Initialize a runtime with primitives and stdlib for scheduled execution.
/// This is the expensive part (~4s) — call it before spawning helper threads.
///
/// `Runtime::new()` installs the VM/symbol thread contexts and loads the stdlib
/// into its per-instance `CompileCtx`; `run_scheduled` threads that SAME cctx
/// through `compile_file`/`execute_scheduled`, so stdlib stays visible.
fn setup_scheduled() -> Runtime {
    Runtime::new()
}

/// Compile and execute Elle source on an already-initialized runtime.
fn run_scheduled(input: &str, rt: &mut Runtime) -> Result<Value, String> {
    let (vm, symbols, cctx) = rt.parts();
    let result = compile_file(input, symbols, cctx, "<test>").map_err(|e| e.message())?;
    let value = vm.execute_scheduled(&result, cctx)?;
    Ok(value)
}

/// Where an Elle program reports the address the kernel gave its socket. The
/// listener stays open until the report arrives, so no other process can take
/// a port the test depends on.
struct Rendezvous {
    listener: std::net::TcpListener,
}

impl Rendezvous {
    fn new() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        Rendezvous { listener }
    }

    /// `body` after a definition of `(report port)`, which sends the port's
    /// address here and answers the port.
    fn program(&self, body: &str) -> String {
        let here = self.listener.local_addr().unwrap().port();
        format!(
            r#"(defn report [port]
                 (let [peer (tcp/connect "127.0.0.1" {here})]
                   (port/write peer (string (port/path port) "\n"))
                   (port/close peer)
                   port))
               {body}"#
        )
    }

    /// The address the program reports. Blocks until it does.
    fn address(self) -> String {
        use std::io::BufRead;
        let (stream, _) = self.listener.accept().unwrap();
        let mut line = String::new();
        std::io::BufReader::new(stream)
            .read_line(&mut line)
            .unwrap();
        line.trim_end().to_string()
    }
}

// --- Minimal SIG_IO test ---

#[test]
fn test_stream_write_via_scheduled() {
    // Simplest possible SIG_IO roundtrip: write to /dev/null
    let result = eval_scheduled(
        r#"(let [p (port/open "/dev/null" :write)]
             (port/write p "hello")
             (port/close p)
             true)"#,
    );
    assert!(result.is_ok(), "expected ok, got: {:?}", result);
}

// --- Scheduled I/O tests (TCP echo, etc.) ---

#[test]
fn test_tcp_echo_roundtrip() {
    // Listen in Elle on a port the kernel assigns, connect and write from a
    // thread, accept in Elle, read the line.
    use std::io::Write;

    let mut rt = setup_scheduled();
    let rendezvous = Rendezvous::new();
    let code = rendezvous.program(
        r#"(let* [listener (report (tcp/listen "127.0.0.1" 0))
               conn (tcp/accept listener)
               line (port/read-line conn)]
          (port/close conn)
          (port/close listener)
          line)"#,
    );

    let connect_thread = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(rendezvous.address()).unwrap();
        stream.write_all(b"hello-net\n").unwrap();
    });

    let result = run_scheduled(&code, &mut rt).unwrap();
    result.with_string(|s| assert_eq!(s, "hello-net")).unwrap();

    connect_thread.join().unwrap();
}

// UDP recv data must survive the completion path. The result struct
// `{:data ...}` is pre-allocated on the requesting fiber's heap
// (`prim_udp_recv_from`) and filled in place at completion — the iovec receives
// the payload zero-copy into `:data` — so the region-backed bytes are not freed
// before `fiber/resume` hands them back (which would be an arena-lifetime /
// cross-heap UAF). This test asserts the round-tripped bytes survive intact.
#[test]
fn test_udp_roundtrip() {
    // Bind a UDP socket in Elle, send to it from a thread, receive in Elle.
    let mut rt = setup_scheduled();
    let rendezvous = Rendezvous::new();
    let code = rendezvous.program(
        r#"(let* [sock (report (udp/bind "127.0.0.1" 0))
               result (udp/recv-from sock 1024)]
          (port/close sock)
          result)"#,
    );

    // The socket is bound before its address arrives, so the kernel holds the
    // datagram until Elle receives it.
    let send_thread = std::thread::spawn(move || {
        let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.send_to(b"udp-hello", rendezvous.address()).unwrap();
    });

    let result = run_scheduled(&code, &mut rt).unwrap();
    // Result is a struct with :data, :addr, :port
    let fields = result.as_struct().expect("expected struct result");
    use elle::value::heap::TableKey;
    use elle::value::sorted_struct_get;
    let data = sorted_struct_get(fields, &TableKey::keyword("data")).unwrap();
    let data_bytes = data.as_bytes().unwrap();
    assert_eq!(data_bytes, b"udp-hello");

    send_thread.join().unwrap();
}

#[test]
fn test_unix_echo_roundtrip() {
    use std::io::Write;

    // Do expensive VM setup before creating the socket.
    let mut rt = setup_scheduled();

    let sock_path = std::env::temp_dir()
        .join(format!("elle-test-net-unix-{}.sock", std::process::id()))
        .to_str()
        .unwrap()
        .to_string();
    let _ = std::fs::remove_file(&sock_path);

    let path_clone = sock_path.clone();
    let connect_thread = std::thread::spawn(move || {
        for _ in 0..50 {
            match std::os::unix::net::UnixStream::connect(&path_clone) {
                Ok(stream) => {
                    let mut writer = std::io::BufWriter::new(stream);
                    writer.write_all(b"unix-hello\n").unwrap();
                    return;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        panic!("could not connect to {}", path_clone);
    });

    let code = format!(
        r#"(let* [listener (unix/listen "{path}")
               conn (unix/accept listener)
               line (port/read-line conn)]
          (port/close conn)
          (port/close listener)
          line)"#,
        path = sock_path
    );

    let result = run_scheduled(&code, &mut rt).unwrap();
    result.with_string(|s| assert_eq!(s, "unix-hello")).unwrap();

    connect_thread.join().unwrap();
    std::fs::remove_file(&sock_path).ok();
}

#[test]
fn test_tcp_graceful_shutdown() {
    use std::io::{Read, Write};

    let mut rt = setup_scheduled();
    let rendezvous = Rendezvous::new();
    let code = rendezvous.program(
        r#"(let* [listener (report (tcp/listen "127.0.0.1" 0))
               conn (tcp/accept listener)
               line (port/read-line conn)]
          (tcp/shutdown conn :write)
          (port/close conn)
          (port/close listener)
          line)"#,
    );

    // The peer reads to the end of the stream, so its side stays open until
    // Elle shuts the connection down.
    let connect_thread = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(rendezvous.address()).unwrap();
        stream.write_all(b"before-shutdown\n").unwrap();
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty(), "Elle wrote nothing: {rest:?}");
    });

    let result = run_scheduled(&code, &mut rt).unwrap();
    result
        .with_string(|s| assert_eq!(s, "before-shutdown"))
        .unwrap();

    connect_thread.join().unwrap();
}
