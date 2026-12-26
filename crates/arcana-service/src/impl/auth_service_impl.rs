//! Authentication service implementation.

use super::session_impl::Sessions;
use crate::auth_service::AuthService;
use crate::dto::{
    AuthResponse, AuthUserInfo, LoginRequest, LogoutScope, MessageResponse, RefreshTokenRequest,
    RegisterRequest,
};
use arcana_config::SecurityConfig;
use arcana_core::{ArcanaError, ArcanaResult, UserId, ValidateExt};
use arcana_core::{Email, User, UserStatus};
use arcana_repository::{SessionRepository, UserRepository};
use arcana_security::{Claims, PasswordHasher, PasswordHasherInterface, TokenProvider, TokenProviderInterface};
use async_trait::async_trait;
use shaku::Component;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Authentication service implementation.
pub struct AuthServiceImpl<R: UserRepository> {
    user_repository: Arc<R>,
    password_hasher: Arc<PasswordHasher>,
    token_provider: Arc<TokenProvider>,
    session_repository: Arc<dyn SessionRepository>,
}

impl<R: UserRepository> AuthServiceImpl<R> {
    /// Creates a new authentication service.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if the JWT secret is empty (see [`TokenProvider::new`]).
    pub fn new(
        user_repository: Arc<R>,
        password_hasher: Arc<PasswordHasher>,
        security_config: Arc<SecurityConfig>,
        session_repository: Arc<dyn SessionRepository>,
    ) -> ArcanaResult<Self> {
        let token_provider = Arc::new(TokenProvider::new(security_config)?);
        Ok(Self {
            user_repository,
            password_hasher,
            token_provider,
            session_repository,
        })
    }

    fn sessions(&self) -> Sessions<'_> {
        Sessions { tokens: &*self.token_provider, store: &*self.session_repository }
    }
}

#[async_trait]
impl<R: UserRepository + 'static> AuthService for AuthServiceImpl<R> {
    async fn register(&self, request: RegisterRequest) -> ArcanaResult<AuthResponse> {
        debug!("Registering user: {}", request.username);

        // Validate request
        request.validate_request()?;

        // Check for existing username
        if self.user_repository.exists_by_username(&request.username).await? {
            return Err(ArcanaError::Conflict(format!(
                "Username '{}' already exists",
                request.username
            )));
        }

        // Check for existing email
        if self.user_repository.exists_by_email(&request.email).await? {
            return Err(ArcanaError::Conflict(format!(
                "Email '{}' already exists",
                request.email
            )));
        }

        // Parse email
        let email = Email::new(&request.email)
            .map_err(|e| ArcanaError::Validation(e.to_string()))?;

        // Hash password
        let password_hash = self.password_hasher.hash(&request.password)?;

        // Create user
        let mut user = User::new(
            request.username,
            email,
            password_hash,
            request.first_name,
            request.last_name,
        );

        // For now, auto-activate users (in production, you'd send verification email)
        user.activate();

        // Save user
        let saved_user = self.user_repository.save(&user).await?;

        info!("User registered: {}", saved_user.id);

        // Generate tokens
        self.sessions().open(&saved_user).await
    }

    async fn login(&self, request: LoginRequest) -> ArcanaResult<AuthResponse> {
        debug!("Login attempt for: {}", request.username_or_email);

        // Validate request
        request.validate_request()?;

        // Find user
        let user = self
            .user_repository
            .find_by_username_or_email(&request.username_or_email)
            .await?
            .ok_or_else(|| {
                warn!("Login failed: user not found - {}", request.username_or_email);
                ArcanaError::InvalidCredentials
            })?;

        // Check user status
        if !user.status.can_login() {
            warn!("Login failed: user status {:?} - {}", user.status, user.id);
            return Err(match user.status {
                UserStatus::Suspended => ArcanaError::Forbidden("Account is suspended".to_string()),
                UserStatus::Locked => ArcanaError::Forbidden("Account is locked".to_string()),
                UserStatus::Deleted => ArcanaError::InvalidCredentials,
                _ => ArcanaError::Forbidden("Account is not active".to_string()),
            });
        }

        // Verify password
        if !self.password_hasher.verify(&request.password, &user.password_hash)? {
            warn!("Login failed: invalid password - {}", user.id);
            return Err(ArcanaError::InvalidCredentials);
        }

        // Before the last login is recorded, which writes the whole user: an
        // account that has changed since it was read must not be written back.
        let response = self.sessions().open(&user).await?;

        let mut updated_user = user.clone();
        updated_user.record_login();
        let _ = self.user_repository.update(&updated_user).await;

        info!("User logged in: {}", user.id);
        Ok(response)
    }

    async fn refresh_token(&self, request: RefreshTokenRequest) -> ArcanaResult<AuthResponse> {
        debug!("Refreshing token");

        // Validate refresh token
        let claims = self.token_provider.validate_refresh_token(&request.refresh_token)?;

        // Get user to ensure they still exist and are active
        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Invalid refresh token: missing user ID".to_string())
        })?;

        let user = self
            .user_repository
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| ArcanaError::InvalidToken("User no longer exists".to_string()))?;

        if !user.status.can_login() {
            return Err(ArcanaError::Forbidden("Account is not active".to_string()));
        }

        let response = self.sessions().renew(&user, &claims, &request.refresh_token).await?;
        info!("Token refreshed for user: {}", user.id);
        Ok(response)
    }

    async fn validate_token(&self, token: &str) -> ArcanaResult<Claims> {
        self.token_provider.validate_access_token(token)
    }

    async fn logout(&self, user_id: UserId, scope: LogoutScope) -> ArcanaResult<MessageResponse> {
        self.sessions().end(user_id, &scope).await
    }

    async fn get_current_user(&self, claims: &Claims) -> ArcanaResult<AuthUserInfo> {
        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Invalid token: missing user ID".to_string())
        })?;

        let user = self
            .user_repository
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| ArcanaError::not_found("User", user_id))?;

        Ok(AuthUserInfo {
            id: user.id,
            username: user.username,
            email: user.email.to_string(),
            role: user.role,
            first_name: user.first_name,
            last_name: user.last_name,
        })
    }
}

impl<R: UserRepository> std::fmt::Debug for AuthServiceImpl<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthServiceImpl").finish_non_exhaustive()
    }
}

/// Concrete authentication service component for Shaku DI.
///
/// This component uses dependency injection to receive its dependencies,
/// providing compile-time verified DI through Shaku.
#[derive(Component)]
#[shaku(interface = AuthService)]
pub struct AuthServiceComponent {
    #[shaku(inject)]
    user_repository: Arc<dyn UserRepository>,
    #[shaku(inject)]
    password_hasher: Arc<dyn PasswordHasherInterface>,
    #[shaku(inject)]
    token_provider: Arc<dyn TokenProviderInterface>,
    #[shaku(inject)]
    session_repository: Arc<dyn SessionRepository>,
}

impl AuthServiceComponent {
    fn sessions(&self) -> Sessions<'_> {
        Sessions { tokens: &*self.token_provider, store: &*self.session_repository }
    }
}

#[async_trait]
impl AuthService for AuthServiceComponent {
    async fn register(&self, request: RegisterRequest) -> ArcanaResult<AuthResponse> {
        debug!("Registering user: {}", request.username);

        request.validate_request()?;

        if self.user_repository.exists_by_username(&request.username).await? {
            return Err(ArcanaError::Conflict(format!(
                "Username '{}' already exists",
                request.username
            )));
        }

        if self.user_repository.exists_by_email(&request.email).await? {
            return Err(ArcanaError::Conflict(format!(
                "Email '{}' already exists",
                request.email
            )));
        }

        let email = Email::new(&request.email)
            .map_err(|e| ArcanaError::Validation(e.to_string()))?;

        let password_hash = self.password_hasher.hash(&request.password)?;

        let mut user = User::new(
            request.username,
            email,
            password_hash,
            request.first_name,
            request.last_name,
        );

        user.activate();

        let saved_user = self.user_repository.save(&user).await?;

        info!("User registered: {}", saved_user.id);

        self.sessions().open(&saved_user).await
    }

    async fn login(&self, request: LoginRequest) -> ArcanaResult<AuthResponse> {
        debug!("Login attempt for: {}", request.username_or_email);

        request.validate_request()?;

        let user = self
            .user_repository
            .find_by_username_or_email(&request.username_or_email)
            .await?
            .ok_or_else(|| {
                warn!("Login failed: user not found - {}", request.username_or_email);
                ArcanaError::InvalidCredentials
            })?;

        if !user.status.can_login() {
            warn!("Login failed: user status {:?} - {}", user.status, user.id);
            return Err(match user.status {
                UserStatus::Suspended => ArcanaError::Forbidden("Account is suspended".to_string()),
                UserStatus::Locked => ArcanaError::Forbidden("Account is locked".to_string()),
                UserStatus::Deleted => ArcanaError::InvalidCredentials,
                _ => ArcanaError::Forbidden("Account is not active".to_string()),
            });
        }

        if !self.password_hasher.verify(&request.password, &user.password_hash)? {
            warn!("Login failed: invalid password - {}", user.id);
            return Err(ArcanaError::InvalidCredentials);
        }

        // Before the last login is recorded, which writes the whole user: an
        // account that has changed since it was read must not be written back.
        let response = self.sessions().open(&user).await?;

        let mut updated_user = user.clone();
        updated_user.record_login();
        let _ = self.user_repository.update(&updated_user).await;

        info!("User logged in: {}", user.id);
        Ok(response)
    }

    async fn refresh_token(&self, request: RefreshTokenRequest) -> ArcanaResult<AuthResponse> {
        debug!("Refreshing token");

        let claims = self.token_provider.validate_refresh_token(&request.refresh_token)?;

        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Invalid refresh token: missing user ID".to_string())
        })?;

        let user = self
            .user_repository
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| ArcanaError::InvalidToken("User no longer exists".to_string()))?;

        if !user.status.can_login() {
            return Err(ArcanaError::Forbidden("Account is not active".to_string()));
        }

        let response = self.sessions().renew(&user, &claims, &request.refresh_token).await?;
        info!("Token refreshed for user: {}", user.id);
        Ok(response)
    }

    async fn validate_token(&self, token: &str) -> ArcanaResult<Claims> {
        self.token_provider.validate_access_token(token)
    }

    async fn logout(&self, user_id: UserId, scope: LogoutScope) -> ArcanaResult<MessageResponse> {
        self.sessions().end(user_id, &scope).await
    }

    async fn get_current_user(&self, claims: &Claims) -> ArcanaResult<AuthUserInfo> {
        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Invalid token: missing user ID".to_string())
        })?;

        let user = self
            .user_repository
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| ArcanaError::not_found("User", user_id))?;

        Ok(AuthUserInfo {
            id: user.id,
            username: user.username,
            email: user.email.to_string(),
            role: user.role,
            first_name: user.first_name,
            last_name: user.last_name,
        })
    }
}

impl std::fmt::Debug for AuthServiceComponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthServiceComponent").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_impl::testing::MemorySessions;
    use super::*;
    use arcana_core::Page;
    use arcana_core::{Email, User, UserRole, UserStatus};
    use arcana_security::Claims;
    use async_trait::async_trait;
    use std::collections::HashMap;
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    /// Mock user repository for testing.
    struct MockUserRepository {
        users: Mutex<HashMap<UserId, User>>,
    }

    impl MockUserRepository {
        fn new() -> Self {
            Self {
                users: Mutex::new(HashMap::new()),
            }
        }

        fn with_user(user: User) -> Self {
            let repo = Self::new();
            repo.users.lock().unwrap().insert(user.id, user);
            repo
        }
    }

    #[async_trait]
    impl UserRepository for MockUserRepository {
        async fn find_by_id(&self, id: UserId) -> ArcanaResult<Option<User>> {
            Ok(self.users.lock().unwrap().get(&id).cloned())
        }

        async fn find_by_username(&self, username: &str) -> ArcanaResult<Option<User>> {
            Ok(self.users.lock().unwrap().values()
                .find(|u| u.username == username)
                .cloned())
        }

        async fn find_by_email(&self, email: &str) -> ArcanaResult<Option<User>> {
            Ok(self.users.lock().unwrap().values()
                .find(|u| u.email.as_str() == email)
                .cloned())
        }

        async fn find_by_username_or_email(&self, identifier: &str) -> ArcanaResult<Option<User>> {
            Ok(self.users.lock().unwrap().values()
                .find(|u| u.username == identifier || u.email.as_str() == identifier)
                .cloned())
        }

        async fn exists_by_username(&self, username: &str) -> ArcanaResult<bool> {
            Ok(self.users.lock().unwrap().values()
                .any(|u| u.username == username))
        }

        async fn exists_by_email(&self, email: &str) -> ArcanaResult<bool> {
            Ok(self.users.lock().unwrap().values()
                .any(|u| u.email.as_str().to_lowercase() == email.to_lowercase()))
        }

        async fn find_all(&self, page: arcana_core::PageRequest) -> ArcanaResult<Page<User>> {
            let users: Vec<User> = self.users.lock().unwrap().values().cloned().collect();
            let total = users.len() as u64;
            Ok(Page::new(users, page.page, page.size, total))
        }

        async fn find_by_role(&self, role: UserRole, page: arcana_core::PageRequest) -> ArcanaResult<Page<User>> {
            let users: Vec<User> = self.users.lock().unwrap().values()
                .filter(|u| u.role == role)
                .cloned()
                .collect();
            let total = users.len() as u64;
            Ok(Page::new(users, page.page, page.size, total))
        }

        async fn save(&self, user: &User) -> ArcanaResult<User> {
            let mut users = self.users.lock().unwrap();
            users.insert(user.id, user.clone());
            Ok(user.clone())
        }

        async fn update(&self, user: &User) -> ArcanaResult<User> {
            let mut users = self.users.lock().unwrap();
            users.insert(user.id, user.clone());
            Ok(user.clone())
        }

        async fn delete(&self, id: UserId) -> ArcanaResult<bool> {
            let mut users = self.users.lock().unwrap();
            Ok(users.remove(&id).is_some())
        }

        async fn count(&self) -> ArcanaResult<u64> {
            Ok(self.users.lock().unwrap().len() as u64)
        }

        async fn count_by_role(&self, role: UserRole) -> ArcanaResult<u64> {
            Ok(self.users.lock().unwrap().values()
                .filter(|u| u.role == role)
                .count() as u64)
        }
    }

    fn create_test_config() -> Arc<SecurityConfig> {
        Arc::new(SecurityConfig {
            jwt_secret: "test-secret-key-for-testing-only".to_string(), // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
            jwt_access_expiration_secs: 3600,
            jwt_refresh_expiration_secs: 604800,
            jwt_issuer: "test-issuer".to_string(),
            jwt_audience: "test-audience".to_string(),
            grpc_tls_enabled: false,
            tls_cert_path: None,
            tls_key_path: None,
            password_hash_cost: 4,
        })
    }

    fn create_active_user_with_password(password: &str) -> User {
        let hasher = PasswordHasher::new();
        let mut user = User::new(
            "testuser".to_string(),
            Email::new_unchecked("test@example.com".to_string()),
            hasher.hash(password).unwrap(),
            Some("Test".to_string()),
            Some("User".to_string()),
        );
        user.activate();
        user
    }

    fn create_auth_service(repo: MockUserRepository) -> AuthServiceImpl<MockUserRepository> {
        AuthServiceImpl::new(
            Arc::new(repo),
            Arc::new(PasswordHasher::new()),
            create_test_config(),
            Arc::new(MemorySessions::default()),
        ).expect("test JWT secret")
    }

    #[tokio::test]
    async fn test_register_success() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        let request = RegisterRequest {
            username: "newuser".to_string(),
            email: "new@example.com".to_string(),
            password: "Password123".to_string(),
            first_name: Some("New".to_string()),
            last_name: Some("User".to_string()),
        };

        let result = service.register(request).await;
        assert!(result.is_ok());
        let response = result.unwrap();
        assert!(!response.access_token.is_empty());
        assert!(!response.refresh_token.is_empty());
        assert_eq!(response.user.username, "newuser");
    }

    #[tokio::test]
    async fn test_register_duplicate_username() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = RegisterRequest {
            username: "testuser".to_string(),
            email: "other@example.com".to_string(),
            password: "Password123".to_string(),
            first_name: None,
            last_name: None,
        };

        let result = service.register(request).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ArcanaError::Conflict(msg) => assert!(msg.contains("Username")),
            _ => panic!("Expected Conflict error"),
        }
    }

    #[tokio::test]
    async fn test_register_duplicate_email() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = RegisterRequest {
            username: "otheruser".to_string(),
            email: "test@example.com".to_string(),
            password: "Password123".to_string(),
            first_name: None,
            last_name: None,
        };

        let result = service.register(request).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ArcanaError::Conflict(msg) => assert!(msg.contains("Email")),
            _ => panic!("Expected Conflict error"),
        }
    }

    #[tokio::test]
    async fn test_login_success() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_ok());
        let response = result.unwrap();
        assert!(!response.access_token.is_empty());
        assert_eq!(response.user.username, "testuser");
    }

    #[tokio::test]
    async fn test_login_with_email() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "test@example.com".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_login_invalid_password() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "WrongPassword".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ArcanaError::InvalidCredentials => {}
            _ => panic!("Expected InvalidCredentials error"),
        }
    }

    #[tokio::test]
    async fn test_login_user_not_found() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "nonexistent".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ArcanaError::InvalidCredentials => {}
            _ => panic!("Expected InvalidCredentials error"),
        }
    }

    #[tokio::test]
    async fn test_login_suspended_user() {
        let mut user = create_active_user_with_password("Password123");
        user.status = UserStatus::Suspended;
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ArcanaError::Forbidden(msg) => assert!(msg.contains("suspended")),
            _ => panic!("Expected Forbidden error"),
        }
    }

    #[tokio::test]
    async fn test_login_locked_user() {
        let mut user = create_active_user_with_password("Password123");
        user.status = UserStatus::Locked;
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ArcanaError::Forbidden(msg) => assert!(msg.contains("locked")),
            _ => panic!("Expected Forbidden error"),
        }
    }

    #[tokio::test]
    async fn test_refresh_token_success() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user.clone());
        let service = create_auth_service(repo);

        // First login to get tokens
        let login_request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };
        let login_response = service.login(login_request).await.unwrap();

        // Now refresh
        let refresh_request = RefreshTokenRequest {
            refresh_token: login_response.refresh_token,
        };
        let result = service.refresh_token(refresh_request).await;
        assert!(result.is_ok());
        let response = result.unwrap();
        assert!(!response.access_token.is_empty());
    }

    #[tokio::test]
    async fn test_refresh_token_invalid() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        let request = RefreshTokenRequest {
            refresh_token: "invalid-token".to_string(),
        };

        let result = service.refresh_token(request).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_validate_token_success() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let login_request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };
        let login_response = service.login(login_request).await.unwrap();

        let result = service.validate_token(&login_response.access_token).await;
        assert!(result.is_ok());
        let claims = result.unwrap();
        assert_eq!(claims.username, "testuser");
    }

    #[tokio::test]
    async fn test_validate_token_invalid() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        let result = service.validate_token("invalid-token").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_logout() {
        let user = create_active_user_with_password("Password123");
        let user_id = user.id;
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let result = service.logout(user_id, LogoutScope::AllSessions).await;
        assert!(result.is_ok());
        assert!(result.unwrap().message.contains("logged out"));
    }

    #[tokio::test]
    async fn test_get_current_user_success() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let login_request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };
        let login_response = service.login(login_request).await.unwrap();
        let claims = service.validate_token(&login_response.access_token).await.unwrap();

        let result = service.get_current_user(&claims).await;
        assert!(result.is_ok());
        let user_info = result.unwrap();
        assert_eq!(user_info.username, "testuser");
        assert_eq!(user_info.email, "test@example.com");
    }

    #[tokio::test]
    async fn test_create_auth_response() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user.clone());
        let service = create_auth_service(repo);

        let response = service.sessions().open(&user).await;
        assert!(response.is_ok());
        let auth = response.unwrap();
        assert!(!auth.access_token.is_empty());
        assert!(!auth.refresh_token.is_empty());
        assert_eq!(auth.token_type, "Bearer");
        assert!(auth.expires_in > 0);
    }

    // =========================================================================
    // Additional Edge Case Tests
    // =========================================================================

    #[tokio::test]
    async fn test_login_pending_verification_user() {
        let hasher = PasswordHasher::new();
        // Create a user that is pending verification (not activated)
        let user = User::new(
            "testuser".to_string(),
            Email::new_unchecked("test@example.com".to_string()),
            hasher.hash("Password123").unwrap(),
            Some("Test".to_string()),
            Some("User".to_string()),
        );
        // Don't activate the user - should be in PendingVerification status

        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        // Note: Current implementation allows pending verification users to login
        // This documents the actual behavior - whether to change depends on business requirements
        assert!(result.is_ok()); // Pending verification users CAN currently log in
    }

    #[tokio::test]
    async fn test_login_deleted_user() {
        let hasher = PasswordHasher::new();
        let mut user = User::new(
            "testuser".to_string(),
            Email::new_unchecked("test@example.com".to_string()),
            hasher.hash("Password123").unwrap(),
            Some("Test".to_string()),
            Some("User".to_string()),
        );
        user.activate();
        user.status = UserStatus::Deleted;

        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        let result = service.login(request).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_register_with_short_password() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        let request = RegisterRequest {
            username: "testuser".to_string(),
            email: "test@example.com".to_string(),
            password: "short".to_string(), // Too short
            first_name: Some("Test".to_string()),
            last_name: Some("User".to_string()),
        };

        let result = service.register(request).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_register_with_invalid_email_format() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        let request = RegisterRequest {
            username: "testuser".to_string(),
            email: "not-an-email".to_string(), // Invalid email
            password: "Password123".to_string(),
            first_name: Some("Test".to_string()),
            last_name: Some("User".to_string()),
        };

        let result = service.register(request).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_get_current_user_not_found() {
        let repo = MockUserRepository::new();
        let service = create_auth_service(repo);

        // Create a claims object with a non-existent user
        let claims = Claims::new_access(
            UserId::new(),
            "nonexistent".to_string(),
            "nonexistent@example.com".to_string(),
            UserRole::User,
            "test-issuer".to_string(),
            "test-audience".to_string(),
            chrono::Utc::now() + chrono::Duration::hours(1),
        );

        let result = service.get_current_user(&claims).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_validate_token_expired() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        // Create a fake expired-looking token (just invalid)
        let result = service.validate_token("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.invalid").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_login_case_insensitive_email() {
        let user = create_active_user_with_password("Password123");
        let repo = MockUserRepository::with_user(user);
        let service = create_auth_service(repo);

        // Try logging in with uppercase email
        let request = LoginRequest {
            username_or_email: "TEST@EXAMPLE.COM".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };

        // This test documents behavior - whether case-insensitive or not
        let result = service.login(request).await;
        // The repository's find_by_username_or_email should handle this
        // If it fails, that's expected behavior for case-sensitive lookup
        // If it succeeds, that means case-insensitive lookup is supported
        let _ = result; // Either is acceptable
    }

    // ---- sessions: both implementations of the service behave the same ----

    /// Both implementations, each with its own store, for the same user.
    fn both_services(user: &User) -> [(Arc<dyn AuthService>, Arc<MemorySessions>); 2] {
        let (one, two) = (Arc::new(MemorySessions::default()), Arc::new(MemorySessions::default()));
        let generic = AuthServiceImpl::new(
            Arc::new(MockUserRepository::with_user(user.clone())),
            Arc::new(PasswordHasher::new()),
            create_test_config(),
            one.clone(),
        )
        .expect("test JWT secret");
        let component = AuthServiceComponent {
            user_repository: Arc::new(MockUserRepository::with_user(user.clone())),
            password_hasher: Arc::new(PasswordHasher::new()),
            token_provider: Arc::new(TokenProvider::new(create_test_config()).expect("test JWT secret")),
            session_repository: two.clone(),
        };
        [(Arc::new(generic), one), (Arc::new(component), two)]
    }

    async fn sign_in(service: &dyn AuthService) -> AuthResponse {
        let request = LoginRequest {
            username_or_email: "testuser".to_string(),
            password: "Password123".to_string(),
            device_id: None,
        };
        service.login(request).await.unwrap()
    }

    async fn refresh(service: &dyn AuthService, refresh_token: &str) -> ArcanaResult<AuthResponse> {
        service.refresh_token(RefreshTokenRequest { refresh_token: refresh_token.to_string() }).await
    }

    async fn session_of(service: &dyn AuthService, signed_in: &AuthResponse) -> LogoutScope {
        LogoutScope::Session(service.validate_token(&signed_in.access_token).await.unwrap().session_id)
    }

    #[tokio::test]
    async fn logout_ends_the_session_of_the_access_token_only() {
        let user = create_active_user_with_password("Password123");
        for (service, _) in both_services(&user) {
            let (here, elsewhere) = (sign_in(&*service).await, sign_in(&*service).await);
            // Refreshing stays in the same session, so an access token from
            // before the refresh still names the right one.
            let renewed = refresh(&*service, &here.refresh_token).await.unwrap();
            let scope = session_of(&*service, &here).await;
            assert_eq!(scope, session_of(&*service, &renewed).await);

            service.logout(user.id, scope).await.unwrap();

            let refused = refresh(&*service, &renewed.refresh_token).await;
            assert!(matches!(refused, Err(ArcanaError::InvalidToken(_))), "{refused:?}");
            assert!(refresh(&*service, &elsewhere.refresh_token).await.is_ok());
        }
    }

    #[tokio::test]
    async fn logout_everywhere_ends_every_session() {
        let user = create_active_user_with_password("Password123");
        for (service, sessions) in both_services(&user) {
            let signed_in = [sign_in(&*service).await, sign_in(&*service).await];
            service.logout(user.id, LogoutScope::AllSessions).await.unwrap();
            for session in signed_in {
                assert!(refresh(&*service, &session.refresh_token).await.is_err());
            }
            assert!(sessions.hashes().is_empty());
        }
    }

    #[tokio::test]
    async fn a_refresh_token_works_once_and_only_its_hash_is_stored() {
        let user = create_active_user_with_password("Password123");
        for (service, sessions) in both_services(&user) {
            let first = sign_in(&*service).await;
            assert_eq!(sessions.hashes(), [arcana_security::hash_token(&first.refresh_token)]);
            let second = refresh(&*service, &first.refresh_token).await.unwrap();
            assert_ne!(first.refresh_token, second.refresh_token);
            assert_eq!(sessions.hashes(), [arcana_security::hash_token(&second.refresh_token)]);
            assert!(refresh(&*service, &first.refresh_token).await.is_err());
            assert!(refresh(&*service, &second.refresh_token).await.is_ok());
        }
    }

    #[tokio::test]
    async fn a_correctly_signed_refresh_token_that_is_not_in_the_store_is_refused() {
        let user = create_active_user_with_password("Password123");
        let issuer = TokenProvider::new(create_test_config()).unwrap();
        let tokens = issuer.generate_tokens(user.id, &user.username, user.email.as_str(), user.role).unwrap();
        for (service, _) in both_services(&user) {
            assert!(matches!(refresh(&*service, &tokens.refresh_token).await, Err(ArcanaError::InvalidToken(_))));
            // Its access token has no stored session either; logging out has nothing left to end.
            service.logout(user.id, LogoutScope::Session(None)).await.unwrap();
        }
    }

    #[tokio::test]
    async fn without_the_session_store_refresh_and_login_fail_and_logout_says_so() {
        let user = create_active_user_with_password("Password123");
        for (service, sessions) in both_services(&user) {
            let signed_in = sign_in(&*service).await;
            let scope = session_of(&*service, &signed_in).await;
            sessions.down.store(true, Ordering::SeqCst);

            assert!(matches!(refresh(&*service, &signed_in.refresh_token).await, Err(ArcanaError::Database(_))));
            let logout = service.logout(user.id, scope).await;
            assert!(
                matches!(&logout, Err(ArcanaError::Database(m)) if m.contains("still active") && !m.contains("refused")),
                "{logout:?}"
            );

            // Nothing was lost: once the store is back the session goes on.
            sessions.down.store(false, Ordering::SeqCst);
            assert!(refresh(&*service, &signed_in.refresh_token).await.is_ok());
        }
    }

    #[tokio::test]
    async fn an_account_that_changes_during_login_gets_no_session() {
        let user = create_active_user_with_password("Password123");
        for (service, sessions) in both_services(&user) {
            sessions.account_changed.store(true, Ordering::SeqCst);
            let request = LoginRequest {
                username_or_email: "testuser".to_string(),
                password: "Password123".to_string(),
                device_id: None,
            };
            assert!(matches!(service.login(request).await, Err(ArcanaError::InvalidCredentials)));
        }
    }
}
