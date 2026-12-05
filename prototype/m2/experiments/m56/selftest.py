"""M56 脚手架契约自检 —— 验证 M56.1 / M56.2 的契约条款确实成立。

**不产生任何认知结论**。本脚本只验证工程契约：适配器失败分类、退避留痕、确定性、
ContentStore 生命周期规则、认知任务重新评估路径。

运行：

    source ~/.scnet_env && python3 experiments/m56/selftest.py

* 真实 API 调用共 5 次（确定性 3 + 正常 1 + 空正文 1），全部小 token。
* 限流 / 503 / 传输错误用**注入的 fake opener** 验证，不真实触发（避免烧额度与时间）。
* 退出码 0 = 全部通过；非 0 = 有契约条款不成立。
"""

from __future__ import annotations

import io
import json
import os
import sys
import urllib.error

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from adapter import AdapterError, DeterminismParams, ModelAdapter  # noqa: E402
from cognitive_task import (  # noqa: E402
    TaskLedger,
    build_state_version,
    reassess,
)
from content_store import (  # noqa: E402
    ContentStore,
    ContentStoreError,
    Provenance,
    entries_to_prompt_block,
)

RESULTS: list[tuple[str, bool, str]] = []


def check(name: str, ok: bool, detail: str = "") -> None:
    RESULTS.append((name, ok, detail))
    print(f"[{'PASS' if ok else 'FAIL'}] {name}" + (f" — {detail}" if detail else ""))


# ---------- fake HTTP 层（验证失败分类与重试，不真实触发限流）----------
class FakeResponse:
    def __init__(self, status: int, body: str) -> None:
        self.status = status
        self._body = body

    def read(self) -> bytes:
        return self._body.encode("utf-8")

    def __enter__(self) -> "FakeResponse":
        return self

    def __exit__(self, *exc: object) -> None:
        return None


def fake_opener(sequence: list[object]):
    """按序返回：``FakeResponse`` 视为成功；``HTTPError`` 视为失败。"""
    calls = {"n": 0}

    def opener(request, timeout=None):  # noqa: ANN001
        item = sequence[min(calls["n"], len(sequence) - 1)]
        calls["n"] += 1
        if isinstance(item, urllib.error.HTTPError):
            raise item
        return item

    return opener


def http_error(code: int, message: str) -> urllib.error.HTTPError:
    body = json.dumps({"error": {"message": message, "code": str(code)}}).encode("utf-8")
    return urllib.error.HTTPError("http://x", code, message, {}, io.BytesIO(body))


def ok_response(content: str, finish: str = "stop", reasoning: int = 0) -> FakeResponse:
    return FakeResponse(
        200,
        json.dumps(
            {
                "choices": [
                    {"finish_reason": finish, "message": {"content": content, "role": "assistant"}}
                ],
                "usage": {
                    "prompt_tokens": 10,
                    "completion_tokens": 5,
                    "completion_tokens_details": {"reasoning_tokens": reasoning},
                },
            }
        ),
    )


# ---------- 1. 凭证只从环境 ----------
def test_credential() -> None:
    # 备份真实凭证：本段必须验证「缺失即拒绝」，但不得把真实凭证从环境抹掉
    # （否则后续真实 API 段会用假凭证得到 401）。
    saved = os.environ.pop("SCNET_API_KEY", None)
    try:
        adapter = ModelAdapter()
        try:
            adapter.call([{"role": "user", "content": "x"}])
            check("凭证缺失须拒绝", False, "未抛错")
        except AdapterError as exc:
            check("凭证缺失须拒绝", exc.kind == "Unavailable", f"kind={exc.kind}")
    finally:
        if saved is not None:
            os.environ["SCNET_API_KEY"] = saved

    # 扫生产模块（不含本自检文件——本文件必须包含模式串才能做检查）。
    import re as _re

    pattern = _re.compile(r"sk-[A-Za-z0-9]{12,}")
    hits = []
    for name in ("adapter.py", "content_store.py", "cognitive_task.py"):
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), name)
        if pattern.search(open(path, encoding="utf-8").read()):
            hits.append(name)
    check("生产模块无硬编码凭证", not hits, f"命中={hits}" if hits else "")


# ---------- 2. 五类失败可区分 + 退避留痕 ----------
def test_failure_classes() -> None:
    # fake opener 不发真实请求，故用占位凭证；但**必须先备份真实凭证**，
    # 否则后续真实 API 段会拿到占位值而 401。
    saved = os.environ.get("SCNET_API_KEY")
    os.environ["SCNET_API_KEY"] = "dummy-for-fake-opener"
    try:
        _failure_class_cases()
    finally:
        if saved is None:
            os.environ.pop("SCNET_API_KEY", None)
        else:
            os.environ["SCNET_API_KEY"] = saved


def _failure_class_cases() -> None:
    # 429 → RateLimited，且每次重试留痕
    adapter = ModelAdapter(
        max_attempts=3, backoff_base_ms=1, backoff_cap_ms=2,
        opener=fake_opener([http_error(429, "Request Rate Reaches Maximum Limit")]),
    )
    try:
        adapter.call([{"role": "user", "content": "x"}])
        check("429 须判 RateLimited", False, "未抛错")
    except AdapterError as exc:
        check(
            "429 须判 RateLimited",
            exc.kind == "RateLimited" and exc.attempts == 3,
            f"kind={exc.kind} attempts={exc.attempts}",
        )

    # 503 → Unavailable
    adapter = ModelAdapter(
        max_attempts=2, backoff_base_ms=1, backoff_cap_ms=2,
        opener=fake_opener([http_error(503, "The service is temporarily unavailable.")]),
    )
    try:
        adapter.call([{"role": "user", "content": "x"}])
        check("503 须判 Unavailable", False, "未抛错")
    except AdapterError as exc:
        check("503 须判 Unavailable", exc.kind == "Unavailable", f"kind={exc.kind}")

    # 正文空 + finish_reason=length → EmptyContent（不得当空候选）
    adapter = ModelAdapter(
        max_attempts=1,
        opener=fake_opener([ok_response("", finish="length", reasoning=64)]),
    )
    try:
        adapter.call([{"role": "user", "content": "x"}])
        check("空正文+length 须判 EmptyContent", False, "未抛错")
    except AdapterError as exc:
        check("空正文+length 须判 EmptyContent", exc.kind == "EmptyContent", f"kind={exc.kind}")

    # 非 JSON → ParseFailed
    adapter = ModelAdapter(max_attempts=1, opener=fake_opener([FakeResponse(200, "not-json")]))
    try:
        adapter.call([{"role": "user", "content": "x"}])
        check("非 JSON 须判 ParseFailed", False, "未抛错")
    except AdapterError as exc:
        check("非 JSON 须判 ParseFailed", exc.kind == "ParseFailed", f"kind={exc.kind}")

    # 429 后恢复 → 成功且 retry_count 留痕
    adapter = ModelAdapter(
        max_attempts=3, backoff_base_ms=1, backoff_cap_ms=2,
        opener=fake_opener([http_error(429, "rate"), ok_response('{"ok":true}')]),
    )
    result = adapter.call([{"role": "user", "content": "x"}])
    check(
        "退避后恢复须留痕 retry_count",
        result.retry_count == 1 and len(result.attempts) == 2,
        f"retry={result.retry_count} attempts={len(result.attempts)}",
    )


# ---------- 3. ContentStore 生命周期 ----------
def test_content_store() -> None:
    store = ContentStore(capacity=3)
    prov = Provenance("ModelProposal", "scnet-max@2026-12-06", 1)

    first = store.put("事件：资源区下降到 3000", "EventDescription", prov, (7, 0))
    check("写入分配 content_ref", first.content_ref == 1, f"ref={first.content_ref}")

    # 无 provenance 不得进入旁路
    try:
        store.put("无来源内容", "EventDescription", None)  # type: ignore[arg-type]
        check("无 provenance 须拒绝", False, "未抛错")
    except ContentStoreError:
        check("无 provenance 须拒绝", True)

    # 新解释不覆盖旧解释
    second = store.put(
        "解释：资源下降意味着需要节省",
        "Interpretation",
        prov,
        (7, 1),
        supersedes=first.content_ref,
    )
    chain = store.version_chain(second.content_ref)
    check(
        "新解释不覆盖旧解释（版本链）",
        len(chain) == 2 and store.get(first.content_ref).lifecycle == "Revised",
        f"chain={len(chain)} old_lifecycle={store.get(first.content_ref).lifecycle}",
    )
    check("修订版本号递增", second.version == first.version + 1, f"v{second.version}")

    # 映射缺失 → None，不得回写内核
    check("映射缺失返回 None", store.get(9999) is None)
    check("映射缺失须记审计", any(r["action"] == "miss" for r in store.audit))

    # 上下文渲染只输出结构化事实（在 deprecate 之前渲染，否则候选为空）
    block = entries_to_prompt_block(store.candidates())
    check("上下文块含 ref/type/version/src", "ref=" in block and "src=" in block, f"len={len(block)}")

    # 候选只含 Active（此时 second 仍是 Active，deprecate 后应被排除）
    store.deprecate(second.content_ref, "被后续经历修订")
    check(
        "候选只含 Active",
        all(e.lifecycle == "Active" for e in store.candidates())
        and second.content_ref not in [e.content_ref for e in store.candidates()],
        f"candidates={len(store.candidates())}",
    )

    # 淘汰不静默 + Active 优先保留（拍板：历史条目先走，当前候选后走）
    active_before = {e.content_ref for e in store.candidates()}
    store.put("c", "Relation", prov)
    store.put("d", "Relation", prov)
    bounds = store.describe_bounds()
    evicted_refs = {r["content_ref"] for r in store.evicted}
    check(
        "淘汰不静默（记审计 + 上界自描述）",
        len(store.evicted) >= 1 and bounds["bound_capacity"] == 3,
        f"evicted={len(store.evicted)} cap={bounds['bound_capacity']}",
    )
    check(
        "Active 优先保留（版本链证据不被先淘汰）",
        not (active_before & evicted_refs),
        f"evicted={sorted(evicted_refs)} active_before={sorted(active_before)}",
    )


# ---------- 4. 认知任务生命周期 + 重新评估 ----------
def test_cognitive_lifecycle() -> None:
    ledger = TaskLedger()
    sv = build_state_version(
        {"zones": [10000, 0, 1500, 500]}, "scnet-max", "ctx-v1",
        {"temperature": 0, "seed": 42}, "req-fp-1",
    )

    task = ledger.issue(sv, [{"role": "user", "content": "x"}], ttl_ms=1000, now_ns=0)
    outcome = ledger.validate(task.task_id, sv, now_ns=500_000_000)
    check("状态未变须 Valid", outcome.disposition == "Valid", outcome.disposition)
    ledger.commit(task.task_id, {"response_sha256": "abc"})
    check("Valid 可提交", ledger.tasks[task.task_id].response is not None)

    # 过期 → 重新评估，而非直接丢弃
    task2 = ledger.issue(sv, [{"role": "user", "content": "y"}], ttl_ms=100, now_ns=0)
    out2 = ledger.validate(task2.task_id, sv, now_ns=500_000_000)
    check(
        "过期须给重新评估动作",
        out2.disposition == "Expired" and out2.reassess_action == "RebuildContext",
        f"{out2.disposition}/{out2.reassess_action}",
    )
    try:
        ledger.commit(task2.task_id, {"response_sha256": "x"})
        check("过期结果不得进稳定层", False, "commit 未拒绝")
    except Exception:
        check("过期结果不得进稳定层", True)
    ledger.archive_stale(task2.task_id)
    check("过期结果须留痕", any(r["event"] == "archive_stale" for r in ledger.records))

    # 模型版本失配 → Discard
    task3 = ledger.issue(sv, [{"role": "user", "content": "z"}], ttl_ms=10_000, now_ns=0)
    changed = build_state_version(
        {"zones": [10000, 0, 1500, 500]}, "scnet-max-v2", "ctx-v1",
        {"temperature": 0, "seed": 42}, "req-fp-1",
    )
    out3 = ledger.validate(task3.task_id, changed, now_ns=1000)
    check(
        "模型版本失配须 Discard",
        out3.disposition == "ModelVersionMismatch" and out3.reassess_action == "Discard",
        f"{out3.disposition}/{out3.reassess_action}",
    )

    # reassess 出口
    rebuilt = reassess(out2, rebuild=lambda: "ctx-v2")
    check("重新评估可重建上下文", rebuilt["action"] == "RebuildContext" and rebuilt["context"] == "ctx-v2")

    # 重放使用原始响应
    replayed = TaskLedger.replay_from_records(ledger.records)
    check("重放使用留痕原始响应", len(replayed) == 1 and replayed[0]["task_id"] == task.task_id)


# ---------- 5. 真实 API：确定性与空正文 ----------
def test_real_api() -> None:
    if not os.environ.get("SCNET_API_KEY"):
        check("真实 API 段（跳过）", True, "未设置 SCNET_API_KEY")
        return

    params = DeterminismParams(reasoning_effort="none", max_tokens=256)
    adapter = ModelAdapter(params, max_attempts=3)
    messages = [
        {"role": "system", "content": "只输出 JSON，不要解释。"},
        {"role": "user", "content": '输出一个候选：{"goal_kind":"explore","priority_bp":5000}'},
    ]

    outputs = []
    for i in range(3):
        try:
            result = adapter.call(messages)
            outputs.append(result.response_sha256)
        except AdapterError as exc:
            check(f"真实调用 {i} 成功", False, f"{exc.kind}: {exc.detail}")
            return
    check("确定性：三次逐字节一致", len(set(outputs)) == 1, f"sha={outputs[0][:16]}")

    # 默认推理 + 极小预算 → EmptyContent（实测事实 1）
    greedy = ModelAdapter(
        DeterminismParams(reasoning_effort="", max_tokens=16), max_attempts=2
    )
    try:
        greedy.call([{"role": "user", "content": "用一句话说明什么是记忆巩固。"}])
        check("极小预算下正文可能非空（不作硬断言）", True, "本次未触发 EmptyContent")
    except AdapterError as exc:
        check("极小预算须判 EmptyContent", exc.kind == "EmptyContent", f"kind={exc.kind}")


def main() -> int:
    print("== M56 脚手架契约自检 ==")
    test_credential()
    test_failure_classes()
    test_content_store()
    test_cognitive_lifecycle()
    test_real_api()
    failed = [name for name, ok, _ in RESULTS if not ok]
    print(f"\n== {len(RESULTS) - len(failed)}/{len(RESULTS)} 通过 ==")
    if failed:
        print("失败项：" + ", ".join(failed))
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
