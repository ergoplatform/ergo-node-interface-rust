use ergo_node_interface::node_interface::NodeError;
use ergo_node_interface::NodeInterface;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

/// Starts a local HTTP server which answers GET requests with the status and
/// the body returned by `respond` for the request target
fn start_node(respond: impl Fn(&str) -> (u16, String) + Send + 'static) -> NodeInterface {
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
            let (status, body) = respond(head[0].split(' ').nth(1).unwrap());
            write!(
                stream,
                "HTTP/1.1 {status} \r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    NodeInterface::new("key", "127.0.0.1", &port).unwrap()
}

fn assert_bad_request<T>(result: Result<T, NodeError>, message: &str) {
    match result {
        Err(NodeError::BadRequest(actual)) => assert_eq!(actual, message),
        Err(e) => panic!("unexpected error: {:?}", e),
        Ok(_) => panic!("the error of the node was ignored"),
    }
}

#[test]
fn unknown_box_is_an_error() {
    let body = r#"{"error":404,"reason":"not-found","detail":null}"#;
    let node = start_node(move |_| (404, body.to_string()));

    assert_bad_request(node.serialized_box_from_id(&"00".repeat(32)), body);
}

#[test]
fn wrong_api_key_is_an_error() {
    let node = start_node(|_| {
        let body = r#"{"error":403,"reason":"invalid.api-key","detail":"not authorized"}"#;
        (403, body.to_string())
    });

    assert_bad_request(node.unspent_boxes(), "not authorized");
    assert_bad_request(node.wallet_addresses(), "not authorized");
}

#[test]
fn successful_responses_are_parsed() {
    let address = "9hY16vzHmmfyVBwKeFGHvb2bMFsG94A1u7To1QWtUokACyFVENQ";
    let node = start_node(move |target| match target {
        "/wallet/addresses" => (200, format!("[\"{address}\"]")),
        _ => (200, r#"{"boxId":"00","bytes":"80ade204"}"#.to_string()),
    });

    assert_eq!(node.wallet_addresses().unwrap(), [address]);
    let bytes = node.serialized_box_from_id(&"00".repeat(32)).unwrap();
    assert_eq!(bytes, "80ade204");
}

#[test]
fn disabled_indexer_is_inactive() {
    let node = start_node(|_| {
        let body = r#"{"error":500,"reason":"Internal server error","detail":"Extra indexing is not enabled"}"#;
        (500, body.to_string())
    });

    assert!(!node.indexer_status().unwrap().is_active);
}
