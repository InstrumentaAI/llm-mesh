use serde_json::json;

use super::*;

#[test]
fn validates_a_minimal_predicate_request() {
    let request: DecisionRequest = serde_json::from_value(json!({
        "model": "gpt-6-luna",
        "input": "The package arrived with a broken screen.",
        "questions": [{
            "type": "predicate",
            "name": "damaged",
            "instructions": "Does the customer report a damaged item?"
        }]
    }))
    .unwrap();

    assert_eq!(request.validate(), Ok(()));
}

#[test]
fn accepts_empty_string_and_array_inputs() {
    for input in [json!(""), json!([])] {
        let request: DecisionRequest = serde_json::from_value(json!({
            "model": "gpt-6-luna",
            "input": input,
            "questions": [{
                "type": "predicate",
                "name": "valid",
                "instructions": "Is the input valid?"
            }]
        }))
        .unwrap();

        assert_eq!(request.validate(), Ok(()));
    }
}

#[test]
fn rejects_an_input_with_an_unsupported_type() {
    let request: DecisionRequest = serde_json::from_value(json!({
        "model": "gpt-6-luna",
        "input": {},
        "questions": [{
            "type": "predicate",
            "name": "valid",
            "instructions": "Is the input valid?"
        }]
    }))
    .unwrap();

    assert_eq!(
        request.validate(),
        Err("input must be a string or an array".to_owned())
    );
}

#[test]
fn rejects_an_empty_question_list() {
    let request: DecisionRequest = serde_json::from_value(json!({
        "model": "gpt-6-luna",
        "input": "hello",
        "questions": []
    }))
    .unwrap();

    assert_eq!(
        request.validate(),
        Err("questions must contain between 1 and 400 items".to_owned())
    );
}

#[test]
fn decodes_answers_and_usage() {
    let response: DecisionResponse = serde_json::from_value(json!({
        "model": "gpt-6-luna",
        "answers": [{
            "type": "predicate",
            "name": "damaged",
            "probability": 0.95
        }],
        "usage": {
            "input_tokens": 42,
            "input_tokens_details": {"cached_tokens": 0},
            "output_tokens": 0,
            "total_tokens": 42
        }
    }))
    .unwrap();

    assert_eq!(response.answers[0]["type"], "predicate");
    assert_eq!(response.total_tokens(), 42);
    assert_eq!(
        response.usage.extra["input_tokens_details"]["cached_tokens"],
        0
    );
}
