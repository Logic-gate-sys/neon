"""Replaceable model-provider boundary and OpenAI-compatible HTTP adapter."""
from __future__ import annotations

import json
import os
from dataclasses import dataclass
from typing import Protocol
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen


class ModelProviderError(RuntimeError):
    """A model request failed or returned an unusable response."""


class ModelProvider(Protocol):
    def complete(self, *, system: str, prompt: str) -> str: ...


@dataclass(slots=True)
class OpenAICompatibleProvider:
    """Connect to any chat-completions endpoint using the OpenAI wire format."""

    model: str
    base_url: str
    api_key: str | None = None
    timeout_seconds: float = 45.0

    def __post_init__(self) -> None:
        if not self.model.strip():
            raise ModelProviderError("A model identifier is required.")
        parsed = urlsplit(self.base_url)
        if parsed.scheme not in {"http", "https"} or not parsed.hostname:
            raise ModelProviderError("Model endpoint must be an absolute HTTP or HTTPS URL.")
        if parsed.scheme == "http" and parsed.hostname not in {"localhost", "127.0.0.1", "::1"}:
            raise ModelProviderError("Non-loopback model endpoints must use HTTPS.")
        if parsed.query or parsed.fragment:
            raise ModelProviderError("Model endpoint URLs must not contain a query or fragment.")
        if self.timeout_seconds <= 0:
            raise ModelProviderError("Model request timeout must be positive.")

    @classmethod
    def from_env(cls) -> OpenAICompatibleProvider:
        model = os.getenv("NEON_MODEL")
        if not model:
            raise ModelProviderError("NEON_MODEL must identify the model to use.")
        base_url = os.getenv("NEON_BASE_URL")
        if not base_url:
            raise ModelProviderError(
                "NEON_BASE_URL must be explicitly configured; Neon never chooses a hosted endpoint implicitly."
            )
        try:
            timeout = float(os.getenv("NEON_MODEL_TIMEOUT", "45"))
        except ValueError as exc:
            raise ModelProviderError("NEON_MODEL_TIMEOUT must be a number.") from exc
        return cls(
            model=model,
            api_key=os.getenv("NEON_API_KEY"),
            base_url=base_url,
            timeout_seconds=timeout,
        )

    def complete(self, *, system: str, prompt: str) -> str:
        endpoint = self.base_url.rstrip("/") + "/chat/completions"
        payload = json.dumps({
            "model": self.model,
            "temperature": 0.2,
            "response_format": {"type": "json_object"},
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": prompt},
            ],
        }).encode("utf-8")
        headers = {"Content-Type": "application/json"}
        if self.api_key:
            headers["Authorization"] = f"Bearer {self.api_key}"

        request = Request(endpoint, data=payload, headers=headers, method="POST")
        try:
            with urlopen(request, timeout=self.timeout_seconds) as response:
                result = json.loads(response.read().decode("utf-8"))
        except HTTPError as exc:
            detail = exc.read(2048).decode("utf-8", errors="replace")
            raise ModelProviderError(
                f"Model endpoint returned HTTP {exc.code}: {detail}"
            ) from exc
        except (URLError, TimeoutError, OSError) as exc:
            raise ModelProviderError(f"Could not reach model endpoint: {exc}") from exc
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise ModelProviderError("Model endpoint returned invalid JSON.") from exc

        try:
            content = result["choices"][0]["message"]["content"]
        except (KeyError, IndexError, TypeError) as exc:
            raise ModelProviderError("Model response did not contain a chat completion.") from exc
        if isinstance(content, list):
            content = "".join(
                item.get("text", "") for item in content if isinstance(item, dict)
            )
        if not isinstance(content, str) or not content.strip():
            raise ModelProviderError("Model returned an empty completion.")
        return content
