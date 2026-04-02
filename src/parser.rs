use openapiv3::OpenAPI;

/// Parse an OpenAPI 3.x YAML string into an OpenAPI struct.
pub fn parse_openapi(yaml: &str) -> Result<OpenAPI, serde_yaml::Error> {
    serde_yaml::from_str(yaml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_minimal_spec() {
        let yaml = r#"
openapi: "3.0.0"
info:
  title: Test API
  version: "1.0"
paths: {}
components:
  schemas:
    User:
      type: object
      properties:
        name:
          type: string
        age:
          type: integer
          format: int32
"#;
        let api = parse_openapi(yaml).expect("should parse");
        assert_eq!(api.info.title, "Test API");
        let schemas = &api.components.expect("should have components").schemas;
        assert!(schemas.contains_key("User"));
    }
}
