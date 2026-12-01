"""Synchronous client for the llm-mesh gateway."""

from __future__ import annotations

from collections.abc import Sequence
from types import TracebackType
from typing import Any

import httpx

from llm_mesh.errors import LLMMeshError, error_from_response

# Completions can take minutes, more so when the gateway works through fallbacks. Connecting
# should not.
DEFAULT_TIMEOUT = httpx.Timeout(600, connect=5)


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

    def chat_completion(
        self,
        model: str,
        messages: Sequence[dict[str, Any]],
        *,
        model_fallbacks: Sequence[str] | None = None,
        **params: Any,
    ) -> dict[str, Any]:
        """Create a chat completion through the gateway.

        ``model`` and each name in ``model_fallbacks`` may be an alias or a raw model name. The
        gateway tries them in order. Any other keyword argument is sent unchanged in the request
        body.
        """
        if params.get("stream"):
            raise NotImplementedError("streaming chat completions are not supported yet")

        if isinstance(model_fallbacks, str):
            raise TypeError("model_fallbacks must be a list of model names, not a string")

        body: dict[str, Any] = {"model": model, "messages": list(messages), **params}
        if model_fallbacks:
            body["model_fallbacks"] = list(model_fallbacks)

        return self._post("/v1/chat/completions", body)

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

    def _post(self, path: str, body: dict[str, Any]) -> dict[str, Any]:
        response = self._http_client.post(
            f"{self._base_url}{path}",
            json=body,
            headers={"Authorization": f"Bearer {self._api_key}"},
        )
        if not response.is_success:
            raise error_from_response(response)
        try:
            return response.json()
        except ValueError:
            raise LLMMeshError(
                "gateway response is not JSON", status_code=response.status_code
            ) from None
