//! Request validation failures -> error replies.

use arcana_core::{ErrorResponse, FieldError};
use axum::extract::rejection::JsonRejection;
use validator::{ValidationError, ValidationErrors, ValidationErrorsKind};

/// Reply to a body that is not the expected JSON.
#[must_use]
pub fn invalid_json(rejection: &JsonRejection) -> ErrorResponse {
    ErrorResponse {
        code: "INVALID_JSON".to_string(),
        message: format!("Invalid JSON: {rejection}"),
        details: None,
        trace_id: None,
    }
}

/// Reply to a body that breaks validation rules, naming each field.
#[must_use]
pub fn validation_failed(errors: &ValidationErrors) -> ErrorResponse {
    ErrorResponse {
        code: "VALIDATION_ERROR".to_string(),
        message: "Request validation failed".to_string(),
        details: Some(convert_validation_errors(errors)),
        trace_id: None,
    }
}

/// Flattens nested errors into paths such as `author.name` and `authors[1].name`.
fn convert_validation_errors(errors: &ValidationErrors) -> Vec<FieldError> {
    errors.errors().iter().flat_map(|(field, kind)| field_errors(field, kind)).collect()
}

fn field_errors(field: &str, kind: &ValidationErrorsKind) -> Vec<FieldError> {
    match kind {
        ValidationErrorsKind::Field(errors) => errors.iter().map(|err| field_error(field, err)).collect(),
        ValidationErrorsKind::Struct(nested) => below(field, nested),
        ValidationErrorsKind::List(items) => {
            items.iter().flat_map(|(index, nested)| below(&format!("{field}[{index}]"), nested)).collect()
        }
    }
}

/// The errors of a nested value, with their path put after `parent`.
fn below(parent: &str, nested: &ValidationErrors) -> Vec<FieldError> {
    let mut errors = convert_validation_errors(nested);
    for error in &mut errors {
        error.field = format!("{parent}.{}", error.field);
    }
    errors
}

fn field_error(field: &str, err: &ValidationError) -> FieldError {
    FieldError {
        field: field.to_string(),
        message: err
            .message
            .as_ref()
            .map_or_else(|| format!("Validation failed for field '{field}'"), ToString::to_string),
        code: err.code.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use validator::Validate;

    #[derive(Debug, Deserialize, Validate)]
    struct TestRequest {
        #[validate(length(min = 3, message = "Name must be at least 3 characters"))]
        name: String,
        #[validate(email(message = "Invalid email format"))]
        email: String,
    }

    #[derive(Debug, Deserialize, Validate)]
    struct NestedRequest {
        #[validate(length(min = 1))]
        title: String,
        #[validate(nested)]
        author: TestRequest,
    }

    #[test]
    fn test_convert_validation_errors_single_field() {
        let req = TestRequest {
            name: "ab".to_string(), // Too short
            email: "valid@example.com".to_string(),
        };

        let result = req.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err();
        let field_errors = convert_validation_errors(&errors);

        assert_eq!(field_errors.len(), 1);
        assert_eq!(field_errors[0].field, "name");
        assert_eq!(field_errors[0].message, "Name must be at least 3 characters");
    }

    #[test]
    fn test_convert_validation_errors_multiple_fields() {
        let req = TestRequest {
            name: "ab".to_string(),      // Too short
            email: "invalid".to_string(), // Invalid email
        };

        let result = req.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err();
        let field_errors = convert_validation_errors(&errors);

        assert_eq!(field_errors.len(), 2);

        let field_names: Vec<&str> = field_errors.iter().map(|e| e.field.as_str()).collect();
        assert!(field_names.contains(&"name"));
        assert!(field_names.contains(&"email"));
    }

    #[test]
    fn test_convert_validation_errors_nested() {
        let req = NestedRequest {
            title: "Valid Title".to_string(),
            author: TestRequest {
                name: "ab".to_string(), // Invalid
                email: "valid@example.com".to_string(),
            },
        };

        let result = req.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err();
        let field_errors = convert_validation_errors(&errors);

        assert_eq!(field_errors.len(), 1);
        assert_eq!(field_errors[0].field, "author.name");
    }

    #[test]
    fn test_valid_request_passes() {
        let req = TestRequest {
            name: "Valid Name".to_string(),
            email: "valid@example.com".to_string(),
        };

        let result = req.validate();
        assert!(result.is_ok());
    }

    #[derive(Debug, Deserialize, Validate)]
    struct ListRequest {
        #[validate(nested)]
        authors: Vec<TestRequest>,
    }

    #[test]
    fn list_errors_name_the_item() {
        let author = |name: &str| TestRequest { name: name.into(), email: "valid@example.com".into() };
        let errors = ListRequest { authors: vec![author("alice"), author("ab")] }.validate().unwrap_err();

        let reply = validation_failed(&errors);
        assert_eq!((reply.code.as_str(), reply.message.as_str()), ("VALIDATION_ERROR", "Request validation failed"));
        let details = reply.details.unwrap();
        assert_eq!((details.len(), details[0].field.as_str()), (1, "authors[1].name"));
    }

    #[test]
    fn a_rule_without_a_message_gets_one() {
        let author = TestRequest { name: "alice".into(), email: "valid@example.com".into() };
        let errors = NestedRequest { title: String::new(), author }.validate().unwrap_err();
        let details = convert_validation_errors(&errors);
        assert_eq!((details[0].code.as_str(), details[0].message.as_str()), ("length", "Validation failed for field 'title'"));
    }
}
