use ergo_lib::chain::transaction::TxId;
use ergo_lib::ergotree_ir::chain::ergo_box::box_value::BoxValue;
use ergo_lib::ergotree_ir::chain::ergo_box::{ErgoBox, NonMandatoryRegisters};
use ergo_lib::ergotree_ir::ergo_tree::ErgoTree;
use ergo_lib::ergotree_ir::serialization::SigmaSerializable;
use ergo_node_interface::{NodeInterface, ScanId};
use serde_json::{json, Value};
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

fn boxes(count: u16) -> Vec<ErgoBox> {
    let tree = ErgoTree::sigma_parse_bytes(&[0x00, 0x08, 0xd3]).unwrap();
    (0..count)
        .map(|index| {
            ErgoBox::new(
                BoxValue::new(1_000_000 + u64::from(index)).unwrap(),
                tree.clone(),
                None,
                NonMandatoryRegisters::empty(),
                100,
                TxId::zero(),
                index,
            )
            .unwrap()
        })
        .collect()
}

/// Returns the boxes of the page requested by `offset` and `limit`. Like the
/// node, returns at most 500 boxes if no limit is given.
fn page(boxes: &[ErgoBox], target: &str) -> String {
    let parameter = |name: &str, default: usize| {
        let query = target.split_once('?').map_or("", |(_, query)| query);
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .map_or(default, |value| value.parse().unwrap())
    };
    let page: Vec<Value> = boxes
        .iter()
        .skip(parameter("offset", 0))
        .take(parameter("limit", 500))
        .map(|b| json!({ "box": b }))
        .collect();
    json!(page).to_string()
}

#[test]
fn unspent_boxes_returns_all_pages() {
    for count in [0, 3, 500, 1001] {
        let expected = boxes(count);
        let wallet = expected.clone();
        let node = start_node(move |target| {
            assert!(target.starts_with("/wallet/boxes/unspent"));
            page(&wallet, target)
        });

        let actual = node.unspent_boxes().unwrap();
        assert_eq!(actual.len(), expected.len());
        assert_eq!(actual, expected);
    }
}

#[test]
fn scan_boxes_returns_all_pages() {
    let expected = boxes(1001);
    let scan = expected.clone();
    let node = start_node(move |target| {
        assert!(target.starts_with("/scan/unspentBoxes/7"));
        page(&scan, target)
    });

    let actual = node.scan_boxes(ScanId::from(7)).unwrap();
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual, expected);
}

#[test]
fn boxes_of_a_node_without_paging_are_returned_once() {
    let expected = boxes(501);
    let body = json!(expected
        .iter()
        .map(|b| json!({ "box": b }))
        .collect::<Vec<_>>())
    .to_string();
    let node = start_node(move |_| body.clone());

    let actual = node.unspent_boxes().unwrap();
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual, expected);
}
