//! HTTP-based remote user service client for benchmark comparison.
//!
//! This client uses HTTP/JSON for inter-service communication,
//! providing a baseline for comparison with gRPC performance.

use arcana_core::{ArcanaError, ArcanaResult, PageRequest, UserId};
use arcana_service::dto::{
    ChangePasswordRequest, CreateUserRequest, UpdateUserRequest, UpdateUserRoleRequest,
    UpdateUserStatusRequest, UserListResponse, UserResponse,
};
use arcana_service::UserService;
use async_trait::async_trait;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tracing::debug;

/// HTTP-based remote user service client.
///
/// Uses HTTP/1.1 with JSON serialization for inter-service communication.
/// This provides a baseline for comparing with gRPC performance.
pub struct HttpUserServiceClient {
    client: Client,
    base_url: String,
}

impl HttpUserServiceClient {
    /// Creates a new HTTP user service client.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Internal` if the underlying `reqwest` client cannot be built
    /// (e.g. the TLS backend fails to initialize).
    pub fn new(base_url: &str) -> ArcanaResult<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(100)
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .map_err(|e| ArcanaError::Internal(format!("Failed to create HTTP client: {e}")))?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
        })
    }

    /// Creates a new HTTP user service client with custom configuration.
    #[must_use]
    pub fn with_client(client: Client, base_url: &str) -> Self {
        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct HttpCreateUserRequest {
    username: String,
    email: String,
    password: String,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct HttpUpdateUserRequest {
    first_name: Option<String>,
    last_name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct HttpUpdateRoleRequest {
    role: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct HttpUpdateStatusRequest {
    status: String,
    reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct HttpPageResponse<T> {
    data: Vec<T>,
    page: usize,
    size: usize,
    total_elements: u64,
    total_pages: u64,
}

impl From<HttpPageResponse<UserResponse>> for UserListResponse {
    fn from(page: HttpPageResponse<UserResponse>) -> Self {
        Self {
            users: page.data,
            page: page.page,
            size: page.size,
            total_elements: page.total_elements,
            total_pages: page.total_pages,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct HttpExistsResponse {
    exists: bool,
}

#[async_trait]
impl UserService for HttpUserServiceClient {
    async fn create_user(&self, request: CreateUserRequest) -> ArcanaResult<UserResponse> {
        debug!("HTTP CreateUser: {}", request.username);

        let http_request = HttpCreateUserRequest {
            username: request.username,
            email: request.email,
            password: request.password,
            first_name: request.first_name,
            last_name: request.last_name,
        };

        let request = self
            .client
            .post(self.url("/api/v1/users"))
            .json(&http_request);
        fetch(request).await
    }

    async fn get_user(&self, id: UserId) -> ArcanaResult<UserResponse> {
        debug!("HTTP GetUser: {}", id);

        let request = self
            .client
            .get(self.url(&format!("/api/v1/users/{id}")));
        fetch(request).await
    }

    async fn get_user_by_username(&self, username: &str) -> ArcanaResult<UserResponse> {
        debug!("HTTP GetUserByUsername: {}", username);

        let request = self
            .client
            .get(self.url(&format!("/api/v1/users/username/{username}")));
        fetch(request).await
    }

    async fn list_users(&self, page: PageRequest) -> ArcanaResult<UserListResponse> {
        debug!("HTTP ListUsers: page={}, size={}", page.page, page.size);

        let request = self
            .client
            .get(self.url("/api/v1/users"))
            .query(&[("page", page.page.to_string()), ("size", page.size.to_string())]);
        fetch::<HttpPageResponse<UserResponse>>(request).await.map(Into::into)
    }

    async fn update_user(&self, id: UserId, request: UpdateUserRequest) -> ArcanaResult<UserResponse> {
        debug!("HTTP UpdateUser: {}", id);

        let http_request = HttpUpdateUserRequest {
            first_name: request.first_name,
            last_name: request.last_name,
            avatar_url: request.avatar_url,
        };

        let request = self
            .client
            .patch(self.url(&format!("/api/v1/users/{id}")))
            .json(&http_request);
        fetch(request).await
    }

    async fn update_user_role(&self, id: UserId, request: UpdateUserRoleRequest) -> ArcanaResult<UserResponse> {
        debug!("HTTP UpdateUserRole: {}", id);

        let http_request = HttpUpdateRoleRequest {
            role: format!("{:?}", request.role),
        };

        let request = self
            .client
            .patch(self.url(&format!("/api/v1/users/{id}/role")))
            .json(&http_request);
        fetch(request).await
    }

    async fn update_user_status(&self, id: UserId, request: UpdateUserStatusRequest) -> ArcanaResult<UserResponse> {
        debug!("HTTP UpdateUserStatus: {}", id);

        let http_request = HttpUpdateStatusRequest {
            status: format!("{:?}", request.status),
            reason: request.reason,
        };

        let request = self
            .client
            .patch(self.url(&format!("/api/v1/users/{id}/status")))
            .json(&http_request);
        fetch(request).await
    }

    async fn change_password(&self, _id: UserId, _request: ChangePasswordRequest) -> ArcanaResult<()> {
        // Password changes should be handled by auth service
        Err(ArcanaError::Internal("Password change not supported via remote client".to_string()))
    }

    async fn delete_user(&self, id: UserId) -> ArcanaResult<()> {
        debug!("HTTP DeleteUser: {}", id);

        let request = self
            .client
            .delete(self.url(&format!("/api/v1/users/{id}")));
        send(request).await.map(|_| ())
    }

    async fn username_exists(&self, username: &str) -> ArcanaResult<bool> {
        let request = self
            .client
            .get(self.url(&format!("/api/v1/users/username/{username}/exists")));
        Ok(fetch::<HttpExistsResponse>(request).await?.exists)
    }

    async fn email_exists(&self, email: &str) -> ArcanaResult<bool> {
        let request = self
            .client
            .get(self.url(&format!("/api/v1/users/email/{email}/exists")));
        Ok(fetch::<HttpExistsResponse>(request).await?.exists)
    }
}

/// Creates a shareable HTTP user service client.
///
/// # Errors
///
/// Returns `ArcanaError::Internal` if the underlying `reqwest` client cannot be built.
pub fn create_http_user_service(base_url: &str) -> ArcanaResult<Arc<dyn UserService>> {
    let client = HttpUserServiceClient::new(base_url)?;
    Ok(Arc::new(client))
}

/// Sends a request; an error status becomes a domain error.
async fn send(request: RequestBuilder) -> ArcanaResult<Response> {
    let response = request
        .send()
        .await
        .map_err(|e| ArcanaError::Internal(format!("HTTP error: {e}")))?;

    let status = response.status();
    if status.is_success() {
        Ok(response)
    } else {
        Err(map_http_error(status, &response.text().await.unwrap_or_default()))
    }
}

/// Sends a request and reads the JSON reply.
async fn fetch<T: DeserializeOwned>(request: RequestBuilder) -> ArcanaResult<T> {
    send(request)
        .await?
        .json()
        .await
        .map_err(|e| ArcanaError::Internal(format!("JSON parse error: {e}")))
}

fn map_http_error(status: StatusCode, body: &str) -> ArcanaError {
    match status {
        StatusCode::NOT_FOUND => ArcanaError::NotFound {
            resource_type: "Resource",
            id: body.to_string(),
        },
        StatusCode::BAD_REQUEST => ArcanaError::Validation(body.to_string()),
        StatusCode::CONFLICT => ArcanaError::Conflict(body.to_string()),
        StatusCode::UNAUTHORIZED => ArcanaError::InvalidCredentials,
        StatusCode::FORBIDDEN => ArcanaError::Forbidden(body.to_string()),
        _ => ArcanaError::Internal(format!("HTTP error {status}: {body}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_construction() {
        let client = HttpUserServiceClient::new("http://localhost:8080").unwrap();
        assert_eq!(client.url("/api/v1/users"), "http://localhost:8080/api/v1/users");

        let client_trailing = HttpUserServiceClient::new("http://localhost:8080/").unwrap();
        assert_eq!(client_trailing.url("/api/v1/users"), "http://localhost:8080/api/v1/users");
    }

    /// Answers one request with `status` and `body`; returns the URL and the request it saw.
    async fn one_reply(status: &str, body: &str) -> (String, tokio::task::JoinHandle<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let reply = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 8192];
            let read = socket.read(&mut request).await.unwrap();
            socket.write_all(reply.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&request[..read]).into_owned()
        });
        (url, server)
    }

    #[tokio::test]
    async fn list_reads_the_page_of_the_reply() {
        let body = r#"{"data":[],"page":1,"size":5,"total_elements":7,"total_pages":2}"#;
        let (url, server) = one_reply("200 OK", body).await;

        let list = HttpUserServiceClient::new(&url).unwrap().list_users(PageRequest::new(1, 5)).await.unwrap();

        assert_eq!((list.page, list.size, list.total_elements, list.total_pages), (1, 5, 7, 2));
        assert!(server.await.unwrap().starts_with("GET /api/v1/users?page=1&size=5 "));
    }

    #[tokio::test]
    async fn exists_and_delete_read_the_status() {
        let (url, _server) = one_reply("200 OK", r#"{"exists":true}"#).await;
        assert!(HttpUserServiceClient::new(&url).unwrap().username_exists("alice").await.unwrap());

        let (url, server) = one_reply("204 No Content", "").await;
        HttpUserServiceClient::new(&url).unwrap().delete_user(UserId::new()).await.unwrap();
        assert!(server.await.unwrap().starts_with("DELETE /api/v1/users/"));

        let (url, _server) = one_reply("403 Forbidden", "no").await;
        let err = HttpUserServiceClient::new(&url).unwrap().delete_user(UserId::new()).await.unwrap_err();
        assert!(matches!(err, ArcanaError::Forbidden(message) if message == "no"));
    }

    #[tokio::test]
    async fn create_sends_every_field_and_reports_failures() {
        let request = || CreateUserRequest {
            username: "alice".into(),
            email: "alice@example.com".into(),
            password: "pw".into(),
            first_name: Some("Alice".into()),
            last_name: None,
        };

        let (url, server) = one_reply("409 Conflict", "taken").await;
        let err = HttpUserServiceClient::new(&url).unwrap().create_user(request()).await.unwrap_err();
        assert!(matches!(err, ArcanaError::Conflict(message) if message == "taken"));
        assert!(server.await.unwrap().starts_with("POST /api/v1/users "));

        let (url, _server) = one_reply("201 Created", "not json").await;
        let err = HttpUserServiceClient::new(&url).unwrap().create_user(request()).await.unwrap_err();
        assert!(matches!(err, ArcanaError::Internal(message) if message.starts_with("JSON parse error")));
    }
}
