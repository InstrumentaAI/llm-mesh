"""Synchronous client for the llm-mesh gateway."""

from __future__ import annotations

from collections.abc import Sequence
from types import TracebackType
from typing import Any, Literal, overload

import httpx

from llm_mesh.errors import LLMMeshError, error_from_response
from llm_mesh.streaming import ChatCompletionStream, ResponseStream

# Completions can take minutes, more so when the gateway works through fallbacks. Connecting
# should not.
DEFAULT_TIMEOUT = httpx.Timeout(600, connect=5)

EmbeddingInput = str | Sequence[str] | Sequence[int] | Sequence[Sequence[int]]
DecisionInput = str | Sequence[Any]
ResponseInput = str | Sequence[Any]


class LLMMesh:
    """Client for one llm-mesh gateway, authenticated with one client API key.

    The client is thin: it builds requests and returns the gateway's responses. Routing,
    fallbacks, permissions, quotas, and rate limits are all decided by the gateway.

    ``base_url`` is the gateway's address without ``/v1``, for example
    ``http://localhost:8080``. ``timeout`` is in seconds, or an ``httpx.Timeout``; the default
    allows 10 minutes for a response and 5 seconds to connect.

    Pass ``http_client`` instead to control connection pooling, timeouts, or proxies yourself. A
    client passed in this way keeps its own timeout, and :meth:`close` leaves it open.
    """

    def __init__(
        self,
        api_key: str,
        base_url: str,
        *,
        timeout: float | httpx.Timeout | None = None,
        http_client: httpx.Client | None = None,
    ) -> None:
        if http_client is not None and timeout is not None:
            raise ValueError("set the timeout on http_client instead of passing timeout")

        self._api_key = api_key
        self._base_url = base_url.rstrip("/")
        self._owns_http_client = http_client is None
        self._http_client = (
            http_client
            if http_client is not None
            else httpx.Client(timeout=timeout if timeout is not None else DEFAULT_TIMEOUT)
        )

    @overload
    def chat_completion(
        self,
        model: str,
        messages: Sequence[dict[str, Any]],
        *,
        model_fallbacks: list[str] | None = None,
        stream: Literal[False] = False,
        **params: Any,
    ) -> dict[str, Any]: ...

    @overload
    def chat_completion(
        self,
        model: str,
        messages: Sequence[dict[str, Any]],
        *,
        model_fallbacks: list[str] | None = None,
        stream: Literal[True],
        **params: Any,
    ) -> ChatCompletionStream: ...

    @overload
    def chat_completion(
        self,
        model: str,
        messages: Sequence[dict[str, Any]],
        *,
        model_fallbacks: list[str] | None = None,
        stream: bool,
        **params: Any,
    ) -> dict[str, Any] | ChatCompletionStream: ...

    def chat_completion(
        self,
        model: str,
        messages: Sequence[dict[str, Any]],
        *,
        model_fallbacks: list[str] | None = None,
        stream: bool = False,
        **params: Any,
    ) -> dict[str, Any] | ChatCompletionStream:
        """Create a chat completion through the gateway.

        ``model`` and each name in ``model_fallbacks`` may be an alias or a raw model name. The
        gateway tries them in order. Any other keyword argument is sent unchanged in the request
        body. ``stream`` is sent only when true, since the gateway does not stream by default.

        With ``stream=True`` this returns a :class:`ChatCompletionStream` of chunks. An error the
        gateway returns before streaming starts is raised here, as for a buffered request.
        """
        _validate_model_fallbacks(model_fallbacks)

        body: dict[str, Any] = {"model": model, "messages": list(messages), **params}
        if model_fallbacks:
            body["model_fallbacks"] = list(model_fallbacks)

        if stream:
            body["stream"] = True
            return ChatCompletionStream(self._send("/v1/chat/completions", body, stream=True))

        return _json(self._send("/v1/chat/completions", body))

    def embedding(
        self,
        model: str,
        input: EmbeddingInput,
        *,
        model_fallbacks: list[str] | None = None,
        **params: Any,
    ) -> dict[str, Any]:
        """Create embeddings through the gateway.

        ``input`` may be one string, a batch of strings, one token array, or a batch of token
        arrays. Additional keyword arguments, such as ``dimensions`` or ``encoding_format``, are
        sent unchanged. The gateway selects the provider and enforces model permissions and
        client limits.
        """
        _validate_model_fallbacks(model_fallbacks)

        body: dict[str, Any] = {"model": model, "input": input, **params}
        if model_fallbacks:
            body["model_fallbacks"] = list(model_fallbacks)

        return _json(self._send("/v1/embeddings", body))

    def decision(
        self,
        model: str,
        input: DecisionInput,
        questions: Sequence[dict[str, Any]],
        *,
        model_fallbacks: list[str] | None = None,
        **params: Any,
    ) -> dict[str, Any]:
        """Answer structured questions through the gateway's Decisions API.

        ``input`` is the content to evaluate and ``questions`` describes the decisions to make.
        Additional Decision API parameters are sent unchanged. The gateway selects the provider
        and enforces model permissions and client limits.
        """
        _validate_model_fallbacks(model_fallbacks)

        body: dict[str, Any] = {
            "model": model,
            "input": input,
            "questions": list(questions),
            **params,
        }
        if model_fallbacks:
            body["model_fallbacks"] = list(model_fallbacks)

        return _json(self._send("/v1/decisions", body))

    @overload
    def response(
        self,
        model: str,
        input: ResponseInput,
        *,
        model_fallbacks: list[str] | None = None,
        stream: Literal[False] = False,
        **params: Any,
    ) -> dict[str, Any]: ...

    @overload
    def response(
        self,
        model: str,
        input: ResponseInput,
        *,
        model_fallbacks: list[str] | None = None,
        stream: Literal[True],
        **params: Any,
    ) -> ResponseStream: ...

    @overload
    def response(
        self,
        model: str,
        input: ResponseInput,
        *,
        model_fallbacks: list[str] | None = None,
        stream: bool,
        **params: Any,
    ) -> dict[str, Any] | ResponseStream: ...

    def response(
        self,
        model: str,
        input: ResponseInput,
        *,
        model_fallbacks: list[str] | None = None,
        stream: bool = False,
        **params: Any,
    ) -> dict[str, Any] | ResponseStream:
        """Create a buffered or streaming response through the gateway."""
        _validate_model_fallbacks(model_fallbacks)

        body: dict[str, Any] = {"model": model, "input": input, **params}
        if model_fallbacks:
            body["model_fallbacks"] = list(model_fallbacks)

        if stream:
            body["stream"] = True
            return ResponseStream(self._send("/v1/responses", body, stream=True))

        return _json(self._send("/v1/responses", body))

    def models(self) -> dict[str, Any]:
        """List the models currently available to this gateway client."""
        return _json(self._send("/v1/models", method="GET"))

    def close(self) -> None:
        """Close the HTTP client, unless it was supplied by the caller."""
        if self._owns_http_client:
            self._http_client.close()

    def __enter__(self) -> LLMMesh:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        self.close()

    def _send(
        self,
        path: str,
        body: dict[str, Any] | None = None,
        *,
        method: str = "POST",
        stream: bool = False,
    ) -> httpx.Response:
        """Send a gateway request and return the response, raising on an error status.

        With ``stream=True`` the body is left unread and the caller must close the response.
        """
        request_arguments: dict[str, Any] = {
            "headers": {"Authorization": f"Bearer {self._api_key}"}
        }
        if body is not None:
            request_arguments["json"] = body

        request = self._http_client.build_request(
            method, f"{self._base_url}{path}", **request_arguments
        )
        response = self._http_client.send(request, stream=stream)
        if not response.is_success:
            try:
                response.read()
            finally:
                response.close()
            raise error_from_response(response)
        return response


def _json(response: httpx.Response) -> dict[str, Any]:
    try:
        return response.json()
    except ValueError:
        raise LLMMeshError(
            "gateway response is not JSON", status_code=response.status_code
        ) from None


def _validate_model_fallbacks(model_fallbacks: list[str] | None) -> None:
    if model_fallbacks is not None and not isinstance(model_fallbacks, list):
        raise TypeError("model_fallbacks must be a list of model names")
