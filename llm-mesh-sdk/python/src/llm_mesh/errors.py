"""Exceptions raised for gateway error responses."""

from __future__ import annotations

from typing import Any

import httpx


class LLMMeshError(Exception):
    """An error response from the gateway.

    The fields mirror the gateway's error body: ``{"error": {"message", "type", "param",
    "code"}}``. When the body is not in that form, for example an HTML page from a proxy in front
    of the gateway, only ``status_code`` and ``message`` are set.
    """

    def __init__(
        self,
        message: str,
        *,
        status_code: int,
        type: str | None = None,
        code: str | None = None,
        param: str | None = None,
    ) -> None:
        super().__init__(f"{status_code}: {message}")
        self.message = message
        self.status_code = status_code
        self.type = type
        self.code = code
        self.param = param

    def __reduce__(self) -> tuple[Any, ...]:
        # Exceptions are pickled from ``args``, which would drop the keyword-only fields.
        return (_restore, (type(self), self.message, self._fields()))

    def _fields(self) -> dict[str, Any]:
        return {
            "status_code": self.status_code,
            "type": self.type,
            "code": self.code,
            "param": self.param,
        }


class RateLimited(LLMMeshError):
    """The client's request rate limit was reached.

    ``retry_after`` is the number of seconds until the limiting window ends, taken from the
    gateway's ``Retry-After`` header, or ``None`` when the header is absent. Whether and when to
    retry is up to the caller.
    """

    def __init__(self, message: str, *, retry_after: int | None, **fields: Any) -> None:
        super().__init__(message, **fields)
        self.retry_after = retry_after

    def _fields(self) -> dict[str, Any]:
        return {**super()._fields(), "retry_after": self.retry_after}


class QuotaExceeded(LLMMeshError):
    """The client's token budget is used up. Retrying will not succeed until it resets."""


class StreamError(LLMMeshError):
    """A streamed response failed after it started.

    The gateway had already answered with a successful status, so ``status_code`` is that status.
    Chunks yielded before the failure were delivered, but the response is incomplete.
    """


def error_from_response(response: httpx.Response) -> LLMMeshError:
    """Build the exception that matches a gateway error response."""
    try:
        detail = response.json()["error"]
        fields: dict[str, Any] = {
            "status_code": response.status_code,
            "type": detail.get("type"),
            "code": detail.get("code"),
            "param": detail.get("param"),
        }
        message = detail.get("message") or _fallback_message(response)
    except (ValueError, KeyError, TypeError, AttributeError):
        return LLMMeshError(_fallback_message(response), status_code=response.status_code)

    if fields["code"] == "rate_limit_exceeded":
        return RateLimited(message, retry_after=_retry_after(response), **fields)
    if fields["code"] == "quota_exceeded":
        return QuotaExceeded(message, **fields)
    return LLMMeshError(message, **fields)


def _fallback_message(response: httpx.Response) -> str:
    # HTTP/2 responses have no reason phrase.
    return response.reason_phrase or "gateway request failed"


def _restore(cls: type[LLMMeshError], message: str, fields: dict[str, Any]) -> LLMMeshError:
    return cls(message, **fields)


def _retry_after(response: httpx.Response) -> int | None:
    try:
        return int(response.headers["Retry-After"])
    except (KeyError, ValueError):
        return None
