use serde::Deserialize;
use serde_json::Value;

use crate::collectors::schema::Collector;

#[derive(Deserialize)]
struct Vectors {
    valid: Vec<ValidVector>,
    invalid: Vec<InvalidVector>,
    #[serde(default, rename = "validForShare")]
    valid_for_share: Vec<ValidVector>,
    #[serde(default, rename = "invalidForShare")]
    invalid_for_share: Vec<InvalidVector>,
}

#[derive(Deserialize)]
struct ValidVector {
    name: String,
    collector: Value,
}

#[derive(Deserialize)]
struct InvalidVector {
    name: String,
    collector: Value,
    error: String,
}

#[test]
fn vectors() {
    let vectors: Vectors =
        serde_json::from_str(include_str!("../../../../shared/collector-vectors.json"))
            .expect("conformance vectors are valid JSON");
    for vector in vectors.valid {
        let result = Collector::parse(&vector.collector.to_string());
        assert!(result.is_ok(), "{} should parse: {result:?}", vector.name);
    }
    for vector in vectors.invalid {
        let result = Collector::parse(&vector.collector.to_string());
        let error = result.expect_err(&format!("{} should be rejected", vector.name));
        assert!(
            error.to_string().contains(&vector.error),
            "{}: expected error containing {:?}, got {error}",
            vector.name,
            vector.error
        );
    }
    for vector in vectors.valid_for_share {
        let result = Collector::parse(&vector.collector.to_string());
        let collector =
            result.unwrap_or_else(|error| panic!("{} should parse: {error}", vector.name));
        assert!(
            collector.validate_for_share().is_ok(),
            "{} should be shareable",
            vector.name
        );
    }
    for vector in vectors.invalid_for_share {
        let result = Collector::parse(&vector.collector.to_string());
        let collector = result.unwrap_or_else(|error| {
            panic!(
                "{} should parse before share validation: {error}",
                vector.name
            )
        });
        let error = collector
            .validate_for_share()
            .expect_err(&format!("{} should fail share validation", vector.name));
        assert!(
            error.to_string().contains(&vector.error),
            "{}: expected share error containing {:?}, got {error}",
            vector.name,
            vector.error
        );
    }
}
