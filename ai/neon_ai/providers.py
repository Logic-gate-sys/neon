"""Replaceable model-provider boundary and OpenAI-compatible HTTP adapter."""
from __future__ import annotations

import json
import os
from dataclasses import dataclass
from typing import Protocol
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen


class ModelProviderError(RuntimeError):
    """A model request failed or returned an unusable response."""


class ModelProvider(Protocol):
    def complete(self, *, system: str, prompt: str) -> str: ...


@dataclass(slots=True)
class OpenAICompatibleProvider:
    """Connect to any chat-completions endpoint using the OpenAI wire format."""

    model: str
    api_key: str | None = None
    base_url: str = "https://api.openai.com/v1"
    timeout_seconds: float = 45.0

    @classmethod
    def from_env(cls) -> "OpenAICompatibleProvider":
        model = os.getenv("NEON_MODEL")
        if not model:
            raise ModelProviderError("NEON_MODEL must identify the model to use.")
        return cls(
            model=model,
            api_key=os.getenv("NEON_API_KEY"),
            base_url=os.getenv("NEON_BASE_URL", "https://api.openai.com/v1"),
            timeout_seconds=float(os.getenv("NEON_MODEL_TIMEOUT", "45")),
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
