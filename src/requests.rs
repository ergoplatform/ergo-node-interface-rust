use crate::node_interface::{NodeError, NodeInterface, Result};
use crate::JsonString;
use json::JsonValue;
use reqwest::blocking::{RequestBuilder, Response};
use reqwest::header::{HeaderValue, CONTENT_TYPE};
use std::collections::HashSet;

impl NodeInterface {
    /// Builds a `HeaderValue` to use for requests with the api key specified
    pub fn get_node_api_header(&self) -> HeaderValue {
        match HeaderValue::from_str(&self.api_key) {
            Ok(k) => k,
            _ => HeaderValue::from_static("None"),
        }
    }

    /// Sets required headers for a request
    pub fn set_req_headers(&self, rb: RequestBuilder) -> RequestBuilder {
        rb.header("accept", "application/json")
            .header("api_key", self.get_node_api_header())
            .header(CONTENT_TYPE, "application/json")
    }

    /// Sends a GET request to the Ergo node
    pub fn send_get_req(&self, endpoint: &str) -> Result<Response> {
        let url = self
            .url
            .join(endpoint)
            .map_err(|e| NodeError::InvalidUrl(e.to_string()))?;
        let client = reqwest::blocking::Client::new().get(url);
        self.set_req_headers(client)
            .send()
            .map_err(|_| NodeError::NodeUnreachable)
    }

    /// Sends a POST request to the Ergo node
    pub fn send_post_req(&self, endpoint: &str, body: String) -> Result<Response> {
        let url = self
            .url
            .join(endpoint)
            .map_err(|e| NodeError::InvalidUrl(e.to_string()))?;
        let client = reqwest::blocking::Client::new().post(url);
        self.set_req_headers(client)
            .body(body)
            .send()
            .map_err(|_| NodeError::NodeUnreachable)
    }

    /// Parses response from node into JSON
    pub fn parse_response_to_json(&self, resp: Result<Response>) -> Result<JsonValue> {
        let text = resp?.text().map_err(|_| {
            NodeError::FailedParsingNodeResponse(
                "Node Response Not Parseable into Text.".to_string(),
            )
        })?;
        let json = json::parse(&text).map_err(|_| NodeError::FailedParsingNodeResponse(text))?;
        Ok(json)
    }

    /// Acquires all boxes from a wallet or scan endpoint, which returns at most
    /// `limit` boxes per request
    pub(crate) fn get_box_pages(&self, endpoint: &str) -> Result<Vec<JsonValue>> {
        const LIMIT: usize = 500;
        let mut box_ids = HashSet::new();
        let mut boxes = vec![];
        for page in 0.. {
            let offset = page * LIMIT;
            let res = self.send_get_req(&format!("{endpoint}&offset={offset}&limit={LIMIT}"));
            let res_json = self.parse_response_to_json(res)?;

            let known_boxes = box_ids.len();
            for wallet_box in res_json.members() {
                let box_json = &wallet_box["box"];
                if box_ids.insert(box_json["boxId"].to_string()) {
                    boxes.push(box_json.clone());
                }
            }
            // Old nodes ignore `offset` and return the same boxes again
            if res_json.len() < LIMIT || box_ids.len() == known_boxes {
                break;
            }
        }
        Ok(boxes)
    }

    /// General function for submitting a Json String body to an endpoint
    /// which also returns a `JsonValue` response.
    pub fn use_json_endpoint_and_check_errors(
        &self,
        endpoint: &str,
        json_body: &JsonString,
    ) -> Result<JsonValue> {
        let res = self.send_post_req(endpoint, json_body.to_string());

        let res_json = self.parse_response_to_json(res)?;
        let error_details = res_json["detail"].to_string();

        // Check if send tx request failed and returned error json
        if error_details != "null" {
            return Err(NodeError::BadRequest(error_details));
        }

        Ok(res_json)
    }
}
