"""M56 实验模型适配器 —— 严格按 `docs/M56.2-MODEL-ACCESS-MEASURED-2026-12-06.md` §8 契约实现。

契约要点（全部来自实测，不来自文档推断）：

1. 并发 = 1 串行（用户既定「本地 1 并发、云端本地一视同仁」；波动限流下最稳）。
2. 429 / 503 指数退避重试，**每次重试留痕**，不得静默。
3. 五类失败必须可区分：``RateLimited`` / ``Unavailable`` / ``EmptyContent`` /
   ``ParseFailed`` / ``Refused``，不得合并为「调用失败」。
4. 按推理开销预留 ``max_tokens``；「正文空 + finish_reason=length」判失败而非空候选。
5. 固定确定性参数组并全量留痕。
6. 凭证**只从环境读取**（``SCNET_API_KEY``），不写入代码、文档、日志、交接件。
7. 本模块不在 ``crates/*/src`` 内、不进 workspace 测试与 CI 主门禁。

实测依据（SCNet-Max）：默认产出思考链，``max_tokens`` 会被推理吃尽导致正文为空；
限流波动型（失败率与请求间隔无单调关系），故不得假设固定 RPM。
"""

from __future__ import annotations

import json
import os
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, field, asdict
from typing import Any

BASE_URL = "https://api.scnet.cn/api/llm/v1"
DEFAULT_MODEL = "SCNet-Max"

# 契约 §8.1.3：五类失败，封闭枚举，不得合并。
FAILURE_KINDS = ("RateLimited", "Unavailable", "EmptyContent", "ParseFailed", "Refused")


class AdapterError(Exception):
    """适配器失败。``kind`` 必须是 ``FAILURE_KINDS`` 之一。"""

    def __init__(self, kind: str, detail: str, attempts: int = 0) -> None:
        if kind not in FAILURE_KINDS:
            raise ValueError(f"kind 必须属于 {FAILURE_KINDS}，得到 {kind!r}")
        super().__init__(f"{kind}: {detail}")
        self.kind = kind
        self.detail = detail
        self.attempts = attempts


@dataclass(frozen=True)
class DeterminismParams:
    """确定性参数组（契约 §8.1.5）。全部字段必须进留痕。

    ``reasoning_effort`` 是实验期的推理预算旋钮（M56.2 §2.3 实测 ``"none"`` 生效）。
    """

    model: str = DEFAULT_MODEL
    temperature: float = 0.0
    seed: int = 42
    reasoning_effort: str = "none"
    max_tokens: int = 512

    def to_body(self, messages: list[dict[str, str]]) -> dict[str, Any]:
        body: dict[str, Any] = {
            "model": self.model,
            "messages": messages,
            "temperature": self.temperature,
            "seed": self.seed,
            "max_tokens": self.max_tokens,
        }
        if self.reasoning_effort:
            body["reasoning_effort"] = self.reasoning_effort
        return body


@dataclass
class AttemptRecord:
    """单次 HTTP 尝试的留痕（契约 §8.1.2：每次重试都要留痕）。"""

    index: int
    started_ns: int
    elapsed_ms: int
    http_status: int | None
    outcome: str  # "ok" | 失败 kind | "retry"
    detail: str = ""
    backoff_ms: int = 0

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


@dataclass
class CallResult:
    """一次成功调用的完整结果与留痕。"""

    content: str
    params: dict[str, Any]
    usage: dict[str, Any]
    finish_reason: str
    request_fingerprint: str
    response_sha256: str
    attempts: list[AttemptRecord] = field(default_factory=list)
    raw_response: dict[str, Any] = field(default_factory=dict)

    @property
    def retry_count(self) -> int:
        return len(self.attempts) - 1

    def to_ledger(self) -> dict[str, Any]:
        """留痕字段（契约 §8.1.5 + M56.1 §4.3）。重放优先用原始响应。"""
        return {
            "params": self.params,
            "usage": self.usage,
            "finish_reason": self.finish_reason,
            "request_fingerprint": self.request_fingerprint,
            "response_sha256": self.response_sha256,
            "retry_count": self.retry_count,
            "attempts": [a.to_dict() for a in self.attempts],
            "content": self.content,
            "raw_response": self.raw_response,
        }


def _fingerprint(body: dict[str, Any]) -> str:
    import hashlib

    canonical = json.dumps(body, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()


def _sha256(text: str) -> str:
    import hashlib

    return hashlib.sha256(text.encode("utf-8")).hexdigest()


class ModelAdapter:
    """串行模型适配器。

    并发 = 1 由调用方串行保证；本类不做线程池、不做并发。
    """

    def __init__(
        self,
        params: DeterminismParams | None = None,
        *,
        base_url: str = BASE_URL,
        max_attempts: int = 5,
        backoff_base_ms: int = 2000,
        backoff_cap_ms: int = 30000,
        timeout_s: int = 180,
        env_var: str = "SCNET_API_KEY",
        opener: Any = None,
    ) -> None:
        self.params = params or DeterminismParams()
        self.base_url = base_url.rstrip("/")
        self.max_attempts = max_attempts
        self.backoff_base_ms = backoff_base_ms
        self.backoff_cap_ms = backoff_cap_ms
        self.timeout_s = timeout_s
        self.env_var = env_var
        # 可注入的 HTTP 开启器：自检用它验证重试与失败分类，避免真实触发限流。
        # 生产调用保持 None（走 urllib.request.urlopen）。
        self._opener = opener

    # --- 凭证：契约 §8.1.6，只从环境读，绝不硬编码 ---
    def _api_key(self) -> str:
        key = os.environ.get(self.env_var, "").strip()
        if not key:
            raise AdapterError(
                "Unavailable",
                f"环境变量 {self.env_var} 未设置（凭证不得硬编码，须由环境注入）",
            )
        return key

    def call(self, messages: list[dict[str, str]]) -> CallResult:
        """执行一次对话调用；失败抛 ``AdapterError``（kind 可区分）。"""
        body = self.params.to_body(messages)
        fingerprint = _fingerprint(body)
        attempts: list[AttemptRecord] = []
        last_kind = "Unavailable"
        last_detail = ""

        for index in range(self.max_attempts):
            started_ns = time.time_ns()
            t0 = time.monotonic()
            status: int | None = None
            raw = ""
            try:
                request = urllib.request.Request(
                    f"{self.base_url}/chat/completions",
                    data=json.dumps(body, ensure_ascii=False).encode("utf-8"),
                    headers={
                        "Content-Type": "application/json",
                        "Authorization": f"Bearer {self._api_key()}",
                    },
                )
                opener = self._opener or urllib.request.urlopen
                with opener(request, timeout=self.timeout_s) as response:
                    status = response.status
                    raw = response.read().decode("utf-8")
            except urllib.error.HTTPError as exc:
                status = exc.code
                raw = exc.read().decode("utf-8", errors="replace")
                elapsed_ms = int((time.monotonic() - t0) * 1000)
                if status == 429:
                    last_kind, last_detail = "RateLimited", _error_message(raw)
                elif status in (500, 502, 503, 504):
                    last_kind, last_detail = "Unavailable", f"HTTP {status}: {_error_message(raw)}"
                else:
                    # 非限流 / 非可用性错误：不重试，直接按 ParseFailed 之外的封闭类上报。
                    raise AdapterError(
                        "Unavailable", f"HTTP {status}: {_error_message(raw)}", len(attempts) + 1
                    ) from exc
                backoff = self._backoff_ms(index)
                attempts.append(
                    AttemptRecord(
                        index=index,
                        started_ns=started_ns,
                        elapsed_ms=elapsed_ms,
                        http_status=status,
                        outcome=last_kind,
                        detail=last_detail,
                        backoff_ms=backoff,
                    )
                )
                if index + 1 < self.max_attempts:
                    time.sleep(backoff / 1000)
                continue
            except (urllib.error.URLError, TimeoutError, OSError) as exc:
                elapsed_ms = int((time.monotonic() - t0) * 1000)
                last_kind, last_detail = "Unavailable", f"transport: {exc}"
                backoff = self._backoff_ms(index)
                attempts.append(
                    AttemptRecord(
                        index=index,
                        started_ns=started_ns,
                        elapsed_ms=elapsed_ms,
                        http_status=None,
                        outcome=last_kind,
                        detail=last_detail,
                        backoff_ms=backoff,
                    )
                )
                if index + 1 < self.max_attempts:
                    time.sleep(backoff / 1000)
                continue

            elapsed_ms = int((time.monotonic() - t0) * 1000)
            try:
                payload = json.loads(raw)
            except json.JSONDecodeError as exc:
                attempts.append(
                    AttemptRecord(index, started_ns, elapsed_ms, status, "ParseFailed", str(exc))
                )
                raise AdapterError("ParseFailed", f"响应非 JSON: {exc}", len(attempts)) from exc

            choice = (payload.get("choices") or [{}])[0]
            message = choice.get("message") or {}
            content = (message.get("content") or "").strip()
            finish_reason = choice.get("finish_reason") or ""
            usage = payload.get("usage") or {}

            # 契约 §8.1.4：正文空 + length = 预算被推理吃尽，判失败而非空候选。
            if not content:
                attempts.append(
                    AttemptRecord(
                        index,
                        started_ns,
                        elapsed_ms,
                        status,
                        "EmptyContent",
                        f"finish_reason={finish_reason} reasoning_tokens="
                        f"{usage.get('completion_tokens_details', {}).get('reasoning_tokens')}",
                    )
                )
                raise AdapterError(
                    "EmptyContent",
                    f"正文为空（finish_reason={finish_reason}）——预算可能被推理吃尽",
                    len(attempts),
                )

            attempts.append(
                AttemptRecord(index, started_ns, elapsed_ms, status, "ok", finish_reason)
            )
            return CallResult(
                content=content,
                params=asdict(self.params),
                usage=usage,
                finish_reason=finish_reason,
                request_fingerprint=fingerprint,
                response_sha256=_sha256(content),
                attempts=attempts,
                raw_response=payload,
            )

        raise AdapterError(last_kind, last_detail, len(attempts))

    def call_json(self, messages: list[dict[str, str]]) -> tuple[Any, CallResult]:
        """要求 JSON 输出并解析；解析失败归 ``ParseFailed``（契约 §8.1.3）。"""
        result = self.call(messages)
        text = result.content.strip()
        if text.startswith("```"):
            text = text.split("\n", 1)[-1].rsplit("```", 1)[0].strip()
        try:
            return json.loads(text), result
        except json.JSONDecodeError as exc:
            raise AdapterError("ParseFailed", f"正文非 JSON: {exc}", len(result.attempts)) from exc

    def _backoff_ms(self, index: int) -> int:
        return min(self.backoff_base_ms * (2**index), self.backoff_cap_ms)


def _error_message(raw: str) -> str:
    try:
        return str(json.loads(raw).get("error", {}).get("message", raw))[:200]
    except (json.JSONDecodeError, AttributeError):
        return raw[:200]
