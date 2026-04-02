# openapi-rust-models

Generate idiomatic Rust structs from OpenAPI 3.x schemas.

A CLI tool that reads an OpenAPI YAML document and outputs Rust structs with `serde` derives, ready to use in your project. Designed for API client code generation workflows — particularly for the [Open Payments](https://openpayments.dev/) specification.

## Features

- Parses OpenAPI 3.x YAML documents
- Generates `#[derive(Debug, Clone, Serialize, Deserialize)]` structs
- Handles `$ref` references, resolving to proper Rust types
- Converts `allOf` to flattened structs with `#[serde(flatten)]`
- Converts `oneOf`/`anyOf` to Rust enums with `Box<T>` variants
- Generates string enums with `Copy + Eq + Hash` derives
- Applies `snake_case` field naming with `#[serde(rename)]`
- Wraps optional fields in `Option<T>` with `skip_serializing_if`
- Handles Rust keyword conflicts (e.g., `type` -> `r#type`)
- Formats output with `prettyplease`

## Installation

```bash
cargo install --path .
```

## Usage

```bash
# Output to stdout
openapi-rust-models path/to/openapi.yaml

# Output to file
openapi-rust-models path/to/openapi.yaml --output models.rs
```

## Example

Given this OpenAPI schema:

```yaml
components:
  schemas:
    Amount:
      type: object
      required: [value, assetCode, assetScale]
      properties:
        value:
          type: string
        assetCode:
          type: string
        assetScale:
          type: integer
          format: int32
    PaymentMethod:
      type: string
      enum: [ilp]
```

The tool generates:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Amount {
    pub value: String,
    #[serde(rename = "assetCode")]
    pub asset_code: String,
    #[serde(rename = "assetScale")]
    pub asset_scale: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PaymentMethod {
    #[serde(rename = "ilp")]
    Ilp,
}
```

## Open Payments

This tool has been tested against the [Open Payments Resource Server](https://github.com/interledger/open-payments-specifications) OpenAPI specification (v1.3.0), successfully generating Rust models for all schema types including `IncomingPayment`, `OutgoingPayment`, `Quote`, and related types.

```bash
openapi-rust-models examples/open-payments-resource-server.yaml
```

## Design Decisions

These choices are informed by the [Kiota Rust discussion](https://github.com/microsoft/kiota/issues/4436):

- **`Box<T>` for enum variants**: Prevents recursive type issues and large variant size disparity
- **`serde` derives on all types**: Aligns with the Rust ecosystem's standard serialization approach
- **`IndexMap` awareness**: Preserves insertion order for properties (important for API compatibility)
- **PascalCase types, snake_case fields**: Idiomatic Rust naming with `#[serde(rename)]` for wire format preservation
- **Kiota-aligned type mappings**: `integer` (no format) -> `i32`, `number` (no format) -> `f32`

## License

MIT
