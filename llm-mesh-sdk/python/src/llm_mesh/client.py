"""Synchronous client for the llm-mesh gateway."""

from __future__ import annotations

from collections.abc import Sequence
from types import TracebackType
from typing import Any

import httpx

from llm_mesh.errors import error_from_response


class LLMMesh:
    """Client for one llm-mesh gateway, authenticated with one client API key.

    The client is thin: it builds requests and returns the gateway's responses. Routing,
    fallbacks, permissions, quotas, and rate limits are all decided by the gateway.

    Pass ``http_client`` to control connection pooling, timeouts, or proxies. A client passed in
    this way is left open by :meth:`close`; its owner closes it.
    """

    def __init__(
        self,
        api_key: str,
        base_url: str,
        *,
        http_client: httpx.Client | None = None,
    ) -> None:
        self._api_key = api_key
        self._base_url = base_url.rstrip("/")
        self._owns_http_client = http_client is None
        self._http_client = http_client if http_client is not None else httpx.Client()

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
        if response.is_error:
            raise error_from_response(response)
        return response.json()
