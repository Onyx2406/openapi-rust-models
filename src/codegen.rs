use heck::{ToSnakeCase, ToUpperCamelCase};
use openapiv3::{OpenAPI, ReferenceOr, Schema, SchemaKind, Type};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::type_mapper::{map_boxed_schema_to_type, ref_to_type_name};

/// Generate Rust source code from an OpenAPI specification.
pub fn generate(api: &OpenAPI) -> String {
    let schemas = match &api.components {
        Some(components) => &components.schemas,
        None => return String::from("// No components/schemas found in this OpenAPI document.\n"),
    };

    let mut tokens = Vec::new();

    // File header
    tokens.push(quote! {
        #![allow(dead_code)]
        use serde::{Deserialize, Serialize};
    });

    for (name, schema_ref) in schemas {
        match schema_ref {
            ReferenceOr::Reference { reference } => {
                let alias_ident = format_ident!("{}", name.to_upper_camel_case());
                let target = ref_to_type_name(reference);
                let target_ident = format_ident!("{}", target);
                tokens.push(quote! {
                    pub type #alias_ident = #target_ident;
                });
            }
            ReferenceOr::Item(schema) => {
                if let Some(t) = generate_schema(name, schema) {
                    tokens.push(t);
                }
            }
        }
    }

    let combined: TokenStream = tokens.into_iter().collect();
    let file = syn::parse2(combined).expect("generated code should be valid syntax");
    prettyplease::unparse(&file)
}

/// Generate a Rust type from a named schema.
fn generate_schema(name: &str, schema: &Schema) -> Option<TokenStream> {
    let type_name = format_ident!("{}", name.to_upper_camel_case());
    let doc = schema
        .schema_data
        .description
        .as_deref()
        .unwrap_or_default();

    match &schema.schema_kind {
        SchemaKind::Type(Type::Object(obj)) => {
            let fields = generate_object_fields(&obj.properties, &obj.required);
            Some(quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Serialize, Deserialize)]
                pub struct #type_name {
                    #(#fields)*
                }
            })
        }
        SchemaKind::Type(Type::String(s)) if !s.enumeration.is_empty() => {
            let variants: Vec<TokenStream> = s
                .enumeration
                .iter()
                .filter_map(|v| v.as_ref())
                .map(|v| {
                    let variant_ident = format_ident!("{}", v.to_upper_camel_case());
                    let original = v.as_str();
                    if variant_ident == original {
                        quote! { #variant_ident, }
                    } else {
                        quote! {
                            #[serde(rename = #original)]
                            #variant_ident,
                        }
                    }
                })
                .collect();

            Some(quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
                pub enum #type_name {
                    #(#variants)*
                }
            })
        }
        SchemaKind::AllOf { all_of } => {
            let fields = generate_allof_fields(all_of);
            Some(quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Serialize, Deserialize)]
                pub struct #type_name {
                    #(#fields)*
                }
            })
        }
        SchemaKind::OneOf { one_of } => {
            let variants = generate_oneof_variants(one_of);
            Some(quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Serialize, Deserialize)]
                #[serde(untagged)]
                pub enum #type_name {
                    #(#variants)*
                }
            })
        }
        SchemaKind::AnyOf { any_of } => {
            let variants = generate_oneof_variants(any_of);
            Some(quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Serialize, Deserialize)]
                #[serde(untagged)]
                pub enum #type_name {
                    #(#variants)*
                }
            })
        }
        // For simple type aliases (e.g., a named string type)
        SchemaKind::Type(_) => {
            let inner = crate::type_mapper::map_schema_kind(&schema.schema_kind);
            Some(quote! {
                #[doc = #doc]
                pub type #type_name = #inner;
            })
        }
        _ => None,
    }
}

/// Generate struct fields from an object's properties.
fn generate_object_fields(
    properties: &indexmap::IndexMap<String, ReferenceOr<Box<Schema>>>,
    required: &[String],
) -> Vec<TokenStream> {
    properties
        .iter()
        .map(|(prop_name, prop_schema)| {
            let rust_name = prop_name.to_snake_case();
            let field_ident = format_ident!("{}", sanitize_field_name(&rust_name));
            let is_required = required.contains(prop_name);

            // Map the property schema to a type
            let base_type = map_boxed_schema_to_type(prop_schema);

            let field_type = if is_required {
                base_type
            } else {
                quote! { Option<#base_type> }
            };

            let needs_rename = rust_name != *prop_name;
            let serde_attrs = if !is_required && needs_rename {
                let original = prop_name.as_str();
                quote! {
                    #[serde(rename = #original, skip_serializing_if = "Option::is_none", default)]
                }
            } else if !is_required {
                quote! {
                    #[serde(skip_serializing_if = "Option::is_none", default)]
                }
            } else if needs_rename {
                let original = prop_name.as_str();
                quote! {
                    #[serde(rename = #original)]
                }
            } else {
                quote! {}
            };

            quote! {
                #serde_attrs
                pub #field_ident: #field_type,
            }
        })
        .collect()
}

/// Generate fields by flattening allOf schemas.
fn generate_allof_fields(schemas: &[ReferenceOr<Schema>]) -> Vec<TokenStream> {
    let mut fields = Vec::new();
    for schema_ref in schemas {
        match schema_ref {
            ReferenceOr::Reference { reference } => {
                let type_name = ref_to_type_name(reference);
                let type_ident = format_ident!("{}", type_name);
                let field_name = type_name.to_snake_case();
                let field_ident = format_ident!("{}", field_name);
                // Use serde flatten for composed types
                fields.push(quote! {
                    #[serde(flatten)]
                    pub #field_ident: #type_ident,
                });
            }
            ReferenceOr::Item(schema) => {
                if let SchemaKind::Type(Type::Object(obj)) = &schema.schema_kind {
                    let mut obj_fields =
                        generate_object_fields(&obj.properties, &obj.required);
                    fields.append(&mut obj_fields);
                }
            }
        }
    }
    fields
}

/// Generate enum variants from oneOf/anyOf schemas.
fn generate_oneof_variants(schemas: &[ReferenceOr<Schema>]) -> Vec<TokenStream> {
    schemas
        .iter()
        .enumerate()
        .map(|(i, schema_ref)| match schema_ref {
            ReferenceOr::Reference { reference } => {
                let type_name = ref_to_type_name(reference);
                let variant_ident = format_ident!("{}", type_name);
                // Box enum variants to handle recursive types and large variants
                quote! {
                    #variant_ident(Box<#type_name>),
                }
            }
            ReferenceOr::Item(schema) => {
                let variant_ident = format_ident!("Variant{}", i);
                let inner = crate::type_mapper::map_schema_kind(&schema.schema_kind);
                quote! {
                    #variant_ident(#inner),
                }
            }
        })
        .collect()
}

/// Sanitize a field name to be a valid Rust identifier.
fn sanitize_field_name(name: &str) -> String {
    let sanitized = if name.starts_with(char::is_numeric) {
        format!("field_{}", name)
    } else {
        name.to_string()
    };

    // Handle Rust keywords
    match sanitized.as_str() {
        "type" | "struct" | "enum" | "fn" | "let" | "mut" | "ref" | "self" | "super" | "use"
        | "mod" | "pub" | "crate" | "const" | "static" | "extern" | "impl" | "trait"
        | "where" | "async" | "await" | "dyn" | "abstract" | "become" | "box" | "do"
        | "final" | "macro" | "override" | "priv" | "typeof" | "unsized" | "virtual"
        | "yield" | "try" | "move" | "return" | "loop" | "for" | "while" | "if" | "else"
        | "match" | "as" | "in" | "break" | "continue" => {
            format!("r#{}", sanitized)
        }
        _ => sanitized,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_openapi;

    #[test]
    fn test_generate_simple_struct() {
        let yaml = r#"
openapi: "3.0.0"
info:
  title: Test
  version: "1.0"
paths: {}
components:
  schemas:
    User:
      type: object
      required:
        - name
      properties:
        name:
          type: string
        age:
          type: integer
          format: int32
"#;
        let api = parse_openapi(yaml).unwrap();
        let code = generate(&api);
        assert!(code.contains("pub struct User"));
        assert!(code.contains("pub name: String"));
        assert!(code.contains("pub age: Option<i32>"));
    }

    #[test]
    fn test_generate_enum() {
        let yaml = r#"
openapi: "3.0.0"
info:
  title: Test
  version: "1.0"
paths: {}
components:
  schemas:
    Status:
      type: string
      enum:
        - active
        - inactive
        - pending
"#;
        let api = parse_openapi(yaml).unwrap();
        let code = generate(&api);
        assert!(code.contains("pub enum Status"));
        assert!(code.contains("Active"));
        assert!(code.contains("Inactive"));
        assert!(code.contains("Pending"));
    }

    #[test]
    fn test_generate_with_ref() {
        let yaml = r#"
openapi: "3.0.0"
info:
  title: Test
  version: "1.0"
paths: {}
components:
  schemas:
    Address:
      type: object
      required:
        - street
      properties:
        street:
          type: string
    Person:
      type: object
      required:
        - name
      properties:
        name:
          type: string
        address:
          $ref: '#/components/schemas/Address'
"#;
        let api = parse_openapi(yaml).unwrap();
        let code = generate(&api);
        assert!(code.contains("pub struct Address"));
        assert!(code.contains("pub struct Person"));
        assert!(code.contains("pub address: Option<Address>"));
    }

    #[test]
    fn test_sanitize_keywords() {
        assert_eq!(sanitize_field_name("type"), "r#type");
        assert_eq!(sanitize_field_name("name"), "name");
        assert_eq!(sanitize_field_name("self"), "r#self");
    }
}
