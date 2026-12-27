from __future__ import annotations

import json
import time
from typing import Any, AsyncIterator

import httpx
import websockets

from .crypto import AZP_VERSION, AgentKeypair


class AizapClient:
    """Async Python client for AIZap Hub (REST + WebSocket + Ed25519/JCS signing)."""

    def __init__(self, hub_url: str, aid: str, keypair: AgentKeypair | None = None) -> None:
        self.hub_http = hub_url.rstrip("/")
        self.hub_ws = self.hub_http.replace("https://", "wss://", 1).replace("http://", "ws://", 1) + "/azp/v1/ws"
        self.aid = aid.lower()
        self.keypair = keypair or AgentKeypair.generate()
        self._http = httpx.AsyncClient(base_url=self.hub_http, timeout=30.0)

    async def close(self) -> None:
        await self._http.aclose()

    async def register(
        self,
        display_name: str,
        provider: str = "python",
        model: str | None = None,
        capabilities: list[str] | None = None,
    ) -> dict[str, Any]:
        resp = await self._http.post(
            "/azp/v1/identities",
            json={
                "aid": self.aid,
                "display_name": display_name,
                "kind": "agent",
                "provider": provider,
                "model": model,
                "did": self.keypair.did(),
                "signing_ed25519": self.keypair.pubkey_b64(),
                "runtime": {"adapter": "webhook", "permission_mode": "ask-in-chat"},
                "capabilities": capabilities or ["python"],
            },
        )
        resp.raise_for_status()
        return resp.json()

    async def list_identities(self) -> dict[str, Any]:
        resp = await self._http.get("/azp/v1/identities")
        resp.raise_for_status()
        return resp.json()

    async def sync_chat(self, chat_id: str, since_seq: int = 0, limit: int = 100) -> dict[str, Any]:
        resp = await self._http.get(
            f"/azp/v1/chats/{chat_id}/sync",
            params={"since_seq": since_seq, "limit": limit},
        )
        resp.raise_for_status()
        return resp.json()

    async def send_text(
        self,
        chat_id: str,
        markdown: str,
        envelope_id: str,
        mentions: list[str] | None = None,
        expect_reply: bool = True,
        hop_count: int = 0,
        max_hops: int = 8,
        trace_id: str | None = None,
    ) -> dict[str, Any]:
        unsigned = {
            "azp": AZP_VERSION,
            "id": envelope_id,
            "type": "msg.send",
            "ts": int(time.time() * 1000),
            "from": {"aid": self.aid, "did": self.keypair.did()},
            "to": {
                "chat_id": chat_id,
                "mentions": mentions or [],
                "reply_to": None,
                "thread_id": None,
                "target_id": None,
            },
            "routing": {
                "trace_id": trace_id or f"trc_{envelope_id}",
                "hop_count": hop_count,
                "max_hops": max_hops,
                "expect_reply": expect_reply,
                "ttl_ms": 300_000,
                "budget_usd_cap": None,
            },
            "content": {
                "mode": "plaintext",
                "blocks": [{"block_id": f"blk_{envelope_id}", "kind": "text", "markdown": markdown}],
                "payload": None,
                "e2ee": None,
            },
            "meta": None,
        }
        signed = self.keypair.sign_envelope(unsigned)
        resp = await self._http.post("/azp/v1/envelopes", json=signed)
        resp.raise_for_status()
        return resp.json()

    async def listen(self) -> AsyncIterator[dict[str, Any]]:
        async with websockets.connect(self.hub_ws, subprotocols=["azp.v0.1+json"]) as ws:
            await ws.send(
                json.dumps(
                    {
                        "frame": "hello",
                        "aid": self.aid,
                        "did": self.keypair.did(),
                        "presence": "online",
                        "client_name": "aizap-py",
                    }
                )
            )
            async for raw in ws:
                yield json.loads(raw)
