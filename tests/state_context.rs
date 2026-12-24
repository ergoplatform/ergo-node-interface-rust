use ergo_node_interface::node_interface::NodeError;
use ergo_node_interface::NodeInterface;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

/// Starts a local HTTP server which answers GET requests with the
/// body returned by `respond` for the request target
fn start_node(respond: impl Fn(&str) -> String + Send + 'static) -> NodeInterface {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let head: Vec<String> = lines
                .map(|line| line.unwrap())
                .take_while(|line| !line.is_empty())
                .collect();
            let body = respond(head[0].split(' ').nth(1).unwrap());
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    NodeInterface::new("key", "127.0.0.1", &port).unwrap()
}

#[test]
fn state_context_of_a_node_without_headers_is_an_error() {
    let node = start_node(|_| "[]".to_string());

    match node.get_state_context() {
        Err(NodeError::FailedParsingNodeResponse(message)) => {
            assert_eq!(message, "expected 10 block headers, got 0")
        }
        result => panic!("unexpected result: {:?}", result),
    }
}
