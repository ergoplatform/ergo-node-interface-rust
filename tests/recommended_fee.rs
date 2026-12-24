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
fn recommended_fee_depends_on_the_transaction_size() {
    // Like the node, use 100 bytes and 1 minute for parameters which are not given
    let node = start_node(|target| {
        let parameter = |name: &str, default: u64| {
            let query = target.split_once('?').unwrap().1;
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
                .map_or(default, |value| value.parse().unwrap())
        };
        (parameter("txSize", 100) * 1000 + parameter("waitTime", 1)).to_string()
    });

    assert_eq!(node.get_recommended_fee(2500, 5).unwrap(), 2_500_005);
}
