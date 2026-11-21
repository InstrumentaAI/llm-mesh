use std::{collections::VecDeque, env, sync::Arc, time::Duration};

use async_trait::async_trait;
use futures_util::{StreamExt, stream};
use reqwest::{Client, RequestBuilder, StatusCode};
use serde_json::{Map, Value};

use super::{
    ChatCompletionEventStream, ChatCompletionStreamEvent, Provider, ProviderError,
    ProviderErrorKind, ProviderId, ProviderRegistry, ResponseEventStream, ResponseStreamEvent,
};
use crate::api::v1::models::{
    ChatCompletionChunk, ChatCompletionRequest, ChatCompletionResponse, DecisionRequest,
    DecisionResponse, EmbeddingRequest, EmbeddingResponse, ModelResponse, ResponseRequest,
};

const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_OPENAI_TIMEOUT_SECONDS: u64 = 60;

/// Gateway-controlled settings for the OpenAI provider.
#[derive(Clone)]
pub struct OpenAiProviderConfiguration {
    pub base_url: String,
    pub api_version: Option<String>,
    pub api_key: String,
    pub timeout: Duration,
}

impl OpenAiProviderConfiguration {
    /// Creates OpenAI runtime configuration, applying provider defaults where values are absent.
    pub(crate) fn new(
        base_url: Option<String>,
        api_version: Option<String>,
        api_key: String,
        timeout: Option<Duration>,
    ) -> Self {
        Self {
            base_url: base_url.unwrap_or_else(|| DEFAULT_OPENAI_BASE_URL.to_owned()),
            api_version,
            api_key,
            timeout: timeout.unwrap_or(Duration::from_secs(DEFAULT_OPENAI_TIMEOUT_SECONDS)),
        }
    }

    /**
    Loads the OpenAI configuration from the process environment.

    Returns `None` when no API key is present, so the provider is left out of the registry
    rather than registered in a state where every call would fail.
    */
    pub fn from_env() -> Option<Self> {
        let api_key = env::var("OPENAI_API_KEY").ok()?;
        if api_key.trim().is_empty() {
            return None;
        }

        Some(Self::new(
            env::var("OPENAI_BASE_URL").ok(),
            env::var("OPENAI_API_VERSION").ok(),
            api_key,
            None,
        ))
    }
}

/// Native HTTP implementation of the OpenAI provider.
pub struct OpenAiProvider {
    client: Client,
    configuration: OpenAiProviderConfiguration,
}

/**
State retained while converting an open OpenAI HTTP response into provider events.

`buffer` holds raw response bytes until a complete SSE event delimiter is found. Parsed events
are placed in `parsed_events` and returned one at a time. `finished` prevents any further reads
after the provider sends `[DONE]` or the stream encounters an error.
*/
struct OpenAiStreamState {
    response: reqwest::Response,
    buffer: Vec<u8>,
    parsed_events: VecDeque<ChatCompletionStreamEvent>,
    finished: bool,
}

/**
State retained while converting an open Responses API HTTP response into JSON events.

`buffer` holds partial SSE bytes until a complete event is available. `finished` prevents reads
after a terminal Responses API event or a stream error.
*/
struct OpenAiResponseStreamState {
    response: reqwest::Response,
    buffer: Vec<u8>,
    finished: bool,
}

enum DecodedSseFrame {
    /// A complete SSE event containing a usable `data` field.
    CompleteData(String),
    /// A complete SSE event that contains no usable `data` field.
    IgnoredEvent,
    /// Buffered bytes that do not contain a complete SSE event yet.
    IncompleteData,
}

impl OpenAiProvider {
    /** Creates an OpenAI provider with its HTTP client and runtime configuration. */
    pub fn new(configuration: OpenAiProviderConfiguration) -> Self {
        Self {
            client: Client::new(),
            configuration,
        }
    }

    /** Maps an unsuccessful OpenAI HTTP status to the gateway's provider-error category. */
    fn error_kind(status: StatusCode) -> ProviderErrorKind {
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ProviderErrorKind::Authentication,
            StatusCode::TOO_MANY_REQUESTS => ProviderErrorKind::RateLimit,
            StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY => {
                ProviderErrorKind::InvalidRequest
            }
            StatusCode::SERVICE_UNAVAILABLE => ProviderErrorKind::Overloaded,
            status if status.is_server_error() => ProviderErrorKind::ProviderUnavailable,
            _ => ProviderErrorKind::Unknown,
        }
    }

    /** Extracts OpenAI's error message, falling back when the response has no usable message. */
    fn provider_message(body: &Value) -> String {
        body.pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("OpenAI returned an unsuccessful response")
            .to_owned()
    }

    /** Builds the native OpenAI chat-completions endpoint. */
    fn endpoint(&self) -> String {
        format!(
            "{}/chat/completions",
            self.configuration.base_url.trim_end_matches('/')
        )
    }

    /** Builds the native OpenAI Responses API endpoint. */
    fn response_endpoint(&self) -> String {
        format!(
            "{}/responses",
            self.configuration.base_url.trim_end_matches('/')
        )
    }

    /** Builds the native OpenAI Decisions API endpoint. */
    fn decision_endpoint(&self) -> String {
        format!(
            "{}/decisions",
            self.configuration.base_url.trim_end_matches('/')
        )
    }

    /** Builds the native OpenAI embeddings endpoint. */
    fn embedding_endpoint(&self) -> String {
        format!(
            "{}/embeddings",
            self.configuration.base_url.trim_end_matches('/')
        )
    }

    /** Builds the authenticated HTTP request shared by buffered and streaming completions. */
    fn request_builder(&self, request: &ChatCompletionRequest) -> RequestBuilder {
        let request_builder = self
            .client
            .post(self.endpoint())
            .bearer_auth(&self.configuration.api_key)
            .json(request);

        match &self.configuration.api_version {
            Some(api_version) => request_builder.query(&[("api-version", api_version)]),
            None => request_builder,
        }
    }

    /** Builds an authenticated OpenAI Responses API request. */
    fn response_request_builder(&self, request: &ResponseRequest) -> RequestBuilder {
        let request_builder = self
            .client
            .post(self.response_endpoint())
            .bearer_auth(&self.configuration.api_key)
            .json(request);

        match &self.configuration.api_version {
            Some(api_version) => request_builder.query(&[("api-version", api_version)]),
            None => request_builder,
        }
    }

    /** Builds an authenticated OpenAI Decisions API request. */
    fn decision_request_builder(&self, request: &DecisionRequest) -> RequestBuilder {
        let request_builder = self
            .client
            .post(self.decision_endpoint())
            .bearer_auth(&self.configuration.api_key)
            .json(request);

        match &self.configuration.api_version {
            Some(api_version) => request_builder.query(&[("api-version", api_version)]),
            None => request_builder,
        }
    }

    /** Builds an authenticated OpenAI embeddings request. */
    fn embedding_request_builder(&self, request: &EmbeddingRequest) -> RequestBuilder {
        let request_builder = self
            .client
            .post(self.embedding_endpoint())
            .bearer_auth(&self.configuration.api_key)
            .json(request);

        match &self.configuration.api_version {
            Some(api_version) => request_builder.query(&[("api-version", api_version)]),
            None => request_builder,
        }
    }

    /** Converts a Reqwest transport failure into the gateway's provider error. */
    fn request_error(&self, error: reqwest::Error) -> ProviderError {
        let kind = if error.is_timeout() {
            ProviderErrorKind::Timeout
        } else {
            ProviderErrorKind::ProviderUnavailable
        };
        ProviderError::new(kind, self.id(), None, error.to_string())
    }

    /** Clones a request and forces OpenAI streaming with final usage reporting enabled. */
    fn prepare_streaming_request(request: &ChatCompletionRequest) -> ChatCompletionRequest {
        let mut request = request.clone();
        request.stream = Some(true);

        let mut options = match request.stream_options.take() {
            Some(Value::Object(options)) => options,
            _ => Map::new(),
        };
        options.insert("include_usage".to_owned(), Value::Bool(true));
        request.stream_options = Some(Value::Object(options));
        request
    }

    /** Clones a Responses API request and forces native streaming. */
    fn prepare_response_streaming_request(request: &ResponseRequest) -> ResponseRequest {
        let mut request = request.clone();
        request.stream = Some(true);
        request
    }

    /** Finds the earliest LF or CRLF blank line that terminates an SSE event. */
    fn event_boundary(buffer: &[u8]) -> Option<(usize, usize)> {
        let line_feed = buffer.windows(2).position(|window| window == b"\n\n");
        let carriage_return = buffer.windows(4).position(|window| window == b"\r\n\r\n");

        match (line_feed, carriage_return) {
            (Some(left), Some(right)) if left <= right => Some((left, 2)),
            (Some(_), Some(right)) => Some((right, 4)),
            (Some(index), None) => Some((index, 2)),
            (None, Some(index)) => Some((index, 4)),
            (None, None) => None,
        }
    }

    /** Removes and decodes one complete SSE event from the raw response-byte buffer. */
    fn decode_sse_frame(buffer: &mut Vec<u8>) -> Result<DecodedSseFrame, String> {
        let Some((frame_end, delimiter_length)) = Self::event_boundary(buffer) else {
            return Ok(DecodedSseFrame::IncompleteData);
        };

        let frame = buffer[..frame_end].to_vec();
        buffer.drain(..frame_end + delimiter_length);
        let frame = std::str::from_utf8(&frame)
            .map_err(|error| format!("OpenAI stream contained invalid UTF-8: {error}"))?;
        let data = frame
            .lines()
            .filter_map(|line| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                let (field, value) = line.split_once(':').unwrap_or((line, ""));
                if field != "data" {
                    return None;
                }
                Some(value.strip_prefix(' ').unwrap_or(value))
            })
            .collect::<Vec<_>>();

        if data.is_empty() {
            return Ok(DecodedSseFrame::IgnoredEvent);
        }
        Ok(DecodedSseFrame::CompleteData(data.join("\n")))
    }

    /** Creates a normalized error for an invalid or incomplete successful OpenAI stream. */
    fn stream_error(message: impl Into<String>) -> ProviderError {
        ProviderError::new(
            ProviderErrorKind::Unknown,
            ProviderId::OpenAi,
            Some(StatusCode::OK.as_u16()),
            message,
        )
    }

    /** Converts one complete OpenAI SSE data payload into normalized provider events. */
    fn provider_events(data: &str) -> Result<VecDeque<ChatCompletionStreamEvent>, ProviderError> {
        let mut events = VecDeque::new();
        if data.trim() == "[DONE]" {
            events.push_back(ChatCompletionStreamEvent::Done);
            return Ok(events);
        }

        let chunk = serde_json::from_str::<ChatCompletionChunk>(data).map_err(|error| {
            Self::stream_error(format!("failed to decode OpenAI stream chunk: {error}"))
        })?;
        let total_tokens = chunk
            .usage
            .as_ref()
            .filter(|usage| !usage.is_null())
            .map(|usage| {
                usage
                    .get("total_tokens")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        Self::stream_error(
                            "OpenAI stream usage did not include a valid total_tokens value",
                        )
                    })
            })
            .transpose()?;
        events.push_back(ChatCompletionStreamEvent::Delta(Box::new(chunk)));
        if let Some(total_tokens) = total_tokens {
            events.push_back(ChatCompletionStreamEvent::Usage(total_tokens));
        }
        Ok(events)
    }

    /** Decodes one native Responses API SSE data payload while preserving its complete body. */
    fn response_stream_event(data: &str) -> Result<ResponseStreamEvent, ProviderError> {
        let event = serde_json::from_str::<Value>(data).map_err(|error| {
            Self::stream_error(format!(
                "failed to decode OpenAI Responses API stream event: {error}"
            ))
        })?;
        if event.get("type").and_then(Value::as_str).is_none() {
            return Err(Self::stream_error(
                "OpenAI Responses API stream event did not include a type",
            ));
        }
        let total_tokens = event
            .pointer("/response/usage")
            .filter(|usage| !usage.is_null())
            .map(|usage| {
                usage
                    .get("total_tokens")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        Self::stream_error(
                            "OpenAI Responses API stream usage did not include a valid total_tokens value",
                        )
                    })
            })
            .transpose()?;

        Ok(ResponseStreamEvent {
            event,
            total_tokens,
        })
    }

    /** Returns whether a native Responses API event ends the provider stream. */
    fn is_terminal_response_event(event: &Value) -> bool {
        matches!(
            event.get("type").and_then(Value::as_str),
            Some(
                "response.completed"
                    | "response.incomplete"
                    | "response.failed"
                    | "response.cancelled"
                    | "error"
            )
        )
    }
}

#[async_trait]
impl Provider for OpenAiProvider {
    /** Returns the identifier used to register and route to this provider. */
    fn id(&self) -> ProviderId {
        ProviderId::OpenAi
    }

    /** Sends a buffered chat completion and decodes the complete JSON response. */
    async fn chat_completion(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.id(),
                None,
                "OpenAI API key is not configured",
            ));
        }
        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let response = self
            .request_builder(request)
            .timeout(timeout)
            .send()
            .await
            .map_err(|error| self.request_error(error))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.id(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        response.json().await.map_err(|error| {
            ProviderError::new(
                ProviderErrorKind::Unknown,
                self.id(),
                Some(status.as_u16()),
                format!("failed to decode OpenAI response: {error}"),
            )
        })
    }

    /** Opens an OpenAI SSE response and exposes it as normalized provider events. */
    async fn chat_completion_stream(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionEventStream, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.id(),
                None,
                "OpenAI API key is not configured",
            ));
        }

        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let request = Self::prepare_streaming_request(request);
        let response = tokio::time::timeout(timeout, self.request_builder(&request).send())
            .await
            .map_err(|_| {
                ProviderError::new(
                    ProviderErrorKind::Timeout,
                    self.id(),
                    None,
                    "timed out waiting for OpenAI response headers",
                )
            })?
            .map_err(|error| self.request_error(error))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.id(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        let state = OpenAiStreamState {
            response,
            buffer: Vec::new(),
            parsed_events: VecDeque::new(),
            finished: false,
        };
        let status_code = status.as_u16();
        let events = stream::unfold(state, move |mut state| async move {
            loop {
                if let Some(event) = state.parsed_events.pop_front() {
                    return Some((Ok(event), state));
                }
                if state.finished {
                    return None;
                }

                match Self::decode_sse_frame(&mut state.buffer) {
                    Ok(DecodedSseFrame::CompleteData(data)) => {
                        let events = match Self::provider_events(&data) {
                            Ok(events) => events,
                            Err(error) => {
                                state.finished = true;
                                return Some((Err(error), state));
                            }
                        };
                        state.finished = events
                            .iter()
                            .any(|event| matches!(event, ChatCompletionStreamEvent::Done));
                        state.parsed_events.extend(events);
                    }
                    Ok(DecodedSseFrame::IgnoredEvent) => continue,
                    Ok(DecodedSseFrame::IncompleteData) => match state.response.chunk().await {
                        Ok(Some(bytes)) => state.buffer.extend_from_slice(&bytes),
                        Ok(None) if !state.buffer.is_empty() => {
                            state.buffer.extend_from_slice(b"\n\n");
                        }
                        Ok(None) => {
                            state.finished = true;
                            return Some((
                                Err(Self::stream_error(
                                    "OpenAI stream ended before the [DONE] event",
                                )),
                                state,
                            ));
                        }
                        Err(error) => {
                            state.finished = true;
                            let kind = if error.is_timeout() {
                                ProviderErrorKind::Timeout
                            } else {
                                ProviderErrorKind::ProviderUnavailable
                            };
                            return Some((
                                Err(ProviderError::new(
                                    kind,
                                    ProviderId::OpenAi,
                                    Some(status_code),
                                    error.to_string(),
                                )),
                                state,
                            ));
                        }
                    },
                    Err(message) => {
                        state.finished = true;
                        return Some((Err(Self::stream_error(message)), state));
                    }
                }
            }
        })
        .boxed();

        Ok(events)
    }

    /** Sends a buffered Decisions API request and decodes the complete JSON response. */
    async fn decision(&self, request: &DecisionRequest) -> Result<DecisionResponse, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.id(),
                None,
                "OpenAI API key is not configured",
            ));
        }

        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let response = self
            .decision_request_builder(request)
            .timeout(timeout)
            .send()
            .await
            .map_err(|error| self.request_error(error))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.id(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        response.json().await.map_err(|error| {
            ProviderError::new(
                ProviderErrorKind::Unknown,
                self.id(),
                Some(status.as_u16()),
                format!("failed to decode OpenAI decision response: {error}"),
            )
        })
    }

    /** Sends a buffered embeddings request and decodes the complete JSON response. */
    async fn embedding(
        &self,
        request: &EmbeddingRequest,
    ) -> Result<EmbeddingResponse, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.id(),
                None,
                "OpenAI API key is not configured",
            ));
        }

        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let response = self
            .embedding_request_builder(request)
            .timeout(timeout)
            .send()
            .await
            .map_err(|error| self.request_error(error))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.id(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        response.json().await.map_err(|error| {
            ProviderError::new(
                ProviderErrorKind::Unknown,
                self.id(),
                Some(status.as_u16()),
                format!("failed to decode OpenAI embeddings response: {error}"),
            )
        })
    }

    /** Sends a buffered native OpenAI Responses API request and decodes its JSON result. */
    async fn response(&self, request: &ResponseRequest) -> Result<ModelResponse, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.id(),
                None,
                "OpenAI API key is not configured",
            ));
        }

        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let response = self
            .response_request_builder(request)
            .timeout(timeout)
            .send()
            .await
            .map_err(|error| self.request_error(error))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.id(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        response.json().await.map_err(|error| {
            ProviderError::new(
                ProviderErrorKind::Unknown,
                self.id(),
                Some(status.as_u16()),
                format!("failed to decode OpenAI response: {error}"),
            )
        })
    }

    /** Opens a native OpenAI Responses API SSE response and yields each typed JSON event. */
    async fn response_stream(
        &self,
        request: &ResponseRequest,
    ) -> Result<ResponseEventStream, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.id(),
                None,
                "OpenAI API key is not configured",
            ));
        }

        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let request = Self::prepare_response_streaming_request(request);
        let response =
            tokio::time::timeout(timeout, self.response_request_builder(&request).send())
                .await
                .map_err(|_| {
                    ProviderError::new(
                        ProviderErrorKind::Timeout,
                        self.id(),
                        None,
                        "timed out waiting for OpenAI response headers",
                    )
                })?
                .map_err(|error| self.request_error(error))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.id(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        let state = OpenAiResponseStreamState {
            response,
            buffer: Vec::new(),
            finished: false,
        };
        let status_code = status.as_u16();
        let events = stream::unfold(state, move |mut state| async move {
            loop {
                if state.finished {
                    return None;
                }

                match Self::decode_sse_frame(&mut state.buffer) {
                    Ok(DecodedSseFrame::CompleteData(data)) => {
                        let event = match Self::response_stream_event(&data) {
                            Ok(event) => event,
                            Err(error) => {
                                state.finished = true;
                                return Some((Err(error), state));
                            }
                        };
                        state.finished = Self::is_terminal_response_event(&event.event);
                        return Some((Ok(event), state));
                    }
                    Ok(DecodedSseFrame::IgnoredEvent) => continue,
                    Ok(DecodedSseFrame::IncompleteData) => match state.response.chunk().await {
                        Ok(Some(bytes)) => state.buffer.extend_from_slice(&bytes),
                        Ok(None) if !state.buffer.is_empty() => {
                            state.buffer.extend_from_slice(b"\n\n");
                        }
                        Ok(None) => {
                            state.finished = true;
                            return Some((
                                Err(Self::stream_error(
                                    "OpenAI Responses API stream ended before a terminal event",
                                )),
                                state,
                            ));
                        }
                        Err(error) => {
                            state.finished = true;
                            let kind = if error.is_timeout() {
                                ProviderErrorKind::Timeout
                            } else {
                                ProviderErrorKind::ProviderUnavailable
                            };
                            return Some((
                                Err(ProviderError::new(
                                    kind,
                                    ProviderId::OpenAi,
                                    Some(status_code),
                                    error.to_string(),
                                )),
                                state,
                            ));
                        }
                    },
                    Err(message) => {
                        state.finished = true;
                        return Some((Err(Self::stream_error(message)), state));
                    }
                }
            }
        })
        .boxed();

        Ok(events)
    }
}

/**
Builds the registry of providers this deployment can call.

A provider whose credentials are absent is left out rather than registered in an unusable
state, so an empty registry is the accurate report that nothing can be served yet.
*/
pub fn default_provider_registry() -> ProviderRegistry {
    let mut providers: Vec<Arc<dyn Provider>> = Vec::new();
    if let Some(configuration) = OpenAiProviderConfiguration::from_env() {
        providers.push(Arc::new(OpenAiProvider::new(configuration)));
    }

    ProviderRegistry::new(providers)
}

#[cfg(test)]
mod tests;
