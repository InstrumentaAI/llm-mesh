use serde_json::json;

use super::*;

#[test]
fn serializes_an_openai_compatible_model_list() {
    let response = ModelListResponse {
        object: "list".to_owned(),
        data: vec![ModelObject {
            id: "gpt-6-luna".to_owned(),
            object: "model".to_owned(),
            created: 1_789_156_800,
            owned_by: "openai".to_owned(),
            shutdown_date: None,
        }],
    };

    assert_eq!(
        serde_json::to_value(response).unwrap(),
        json!({
            "object": "list",
            "data": [{
                "id": "gpt-6-luna",
                "object": "model",
                "created": 1_789_156_800_i64,
                "owned_by": "openai",
                "shutdown_date": null
            }]
        })
    );
}
