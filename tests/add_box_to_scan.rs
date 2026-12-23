use ergo_lib::chain::transaction::TxId;
use ergo_lib::ergotree_ir::chain::ergo_box::box_value::BoxValue;
use ergo_lib::ergotree_ir::chain::ergo_box::{ErgoBox, NonMandatoryRegisters};
use ergo_lib::ergotree_ir::ergo_tree::ErgoTree;
use ergo_lib::ergotree_ir::serialization::SigmaSerializable;
use ergo_node_interface::{NodeInterface, ScanId};
use serde_json::{from_slice, json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

/// Reads a request and returns the request line and the body
fn read_request(stream: &TcpStream) -> (String, Vec<u8>) {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line).unwrap();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" {
            break;
        }
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    (request_line, body)
}

#[test]
fn add_box_to_scan_sends_the_box_as_an_object() {
    let ergo_box = ErgoBox::new(
        BoxValue::new(1_000_000).unwrap(),
        ErgoTree::sigma_parse_bytes(&[0x00, 0x08, 0xd3]).unwrap(),
        None,
        NonMandatoryRegisters::empty(),
        100,
        TxId::zero(),
        0,
    )
    .unwrap();
    let box_json = json!(ergo_box);
    let box_id: String = ergo_box.box_id().into();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let node = NodeInterface::new("key", "127.0.0.1", &port).unwrap();
    let server = thread::spawn(move || {
        let mut requests = vec![];
        for response in [&box_json, &json!("added")] {
            let (mut stream, _) = listener.accept().unwrap();
            requests.push(read_request(&stream));
            let body = response.to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
        requests
    });

    node.add_box_to_scan(ScanId::from(7), &box_id).unwrap();

    let requests = server.join().unwrap();
    assert!(requests[0].0.starts_with("GET /utxo/byId/"));
    assert!(requests[1].0.starts_with("POST /scan/addBox "));
    let body: Value = from_slice(&requests[1].1).unwrap();
    assert_eq!(body, json!({ "scanIds": [7], "box": ergo_box }));
}
