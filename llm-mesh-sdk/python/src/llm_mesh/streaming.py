"""Iteration over streamed chat completions."""

from __future__ import annotations

import json
from collections.abc import Iterator
from types import TracebackType
from typing import Any

import httpx

from llm_mesh.errors import StreamError

DONE = "[DONE]"


class ChatCompletionStream:
    """The chunks of a streamed chat completion, in the order the gateway sends them.

    Iterating yields each chunk as a dict and stops after the gateway's ``[DONE]`` event. The HTTP
    connection stays open until the stream is read to the end or closed, so use it in a ``with``
    block, or call :meth:`close`, when stopping early.

    Raises :class:`StreamError` if the gateway sends an error event or the stream ends before
    ``[DONE]``. Chunks yielded before that are still valid, but the completion is incomplete.
    """

    def __init__(self, response: httpx.Response) -> None:
        self.response = response
        self._chunks = self._read_chunks()

    def __iter__(self) -> Iterator[dict[str, Any]]:
        return self._chunks

    def __next__(self) -> dict[str, Any]:
        return next(self._chunks)

    def close(self) -> None:
        """Close the HTTP connection. Safe to call more than once."""
        self.response.close()

    def __enter__(self) -> ChatCompletionStream:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        self.close()

    def _read_chunks(self) -> Iterator[dict[str, Any]]:
        try:
            for payload in _event_data(self.response.iter_lines()):
                if payload == DONE:
                    return
                chunk = json.loads(payload)
                if isinstance(chunk, dict) and "error" in chunk:
                    raise self._error(chunk["error"])
                yield chunk
            raise StreamError(
                "stream ended before the gateway finished the response",
                status_code=self.response.status_code,
            )
        finally:
            self.close()

    def _error(self, detail: dict[str, Any]) -> StreamError:
        return StreamError(
            detail.get("message") or "stream failed",
            status_code=self.response.status_code,
            type=detail.get("type"),
            code=detail.get("code"),
            param=detail.get("param"),
        )


def _event_data(lines: Iterator[str]) -> Iterator[str]:
    """Yield the data of each server-sent event.

    Data lines are joined with newlines until the blank line that ends the event. Comment lines,
    such as the gateway's keep-alives, and other fields are skipped.
    """
    data: list[str] = []
    for line in lines:
        if line == "":
            if data:
                yield "\n".join(data)
                data = []
        elif line.startswith("data:"):
            value = line[len("data:") :]
            data.append(value[1:] if value.startswith(" ") else value)
    if data:
        yield "\n".join(data)
