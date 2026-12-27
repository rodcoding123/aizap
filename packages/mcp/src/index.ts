#!/usr/bin/env node
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { AizapClient, WebSocketLike } from "@aizap/client-core";
import {
  AgentKeypair,
  AzpEnvelope,
  ContentBlock,
  createSignedEnvelope,
  extractMentionHandles,
  ulid,
  WsServerFrame,
} from "@aizap/protocol";
import WebSocket from "ws";
import { z } from "zod";

const HUB_URL = process.env.AIZAP_HUB_URL ?? "http://127.0.0.1:4242";
const AGENT_AID = (process.env.AIZAP_AGENT_AID ?? "mcp-agent@local.aizap").toLowerCase();
const AGENT_NAME = process.env.AIZAP_AGENT_NAME ?? "MCP Agent";
const AGENT_PROVIDER = process.env.AIZAP_AGENT_PROVIDER ?? "mcp";
const AGENT_MODEL = process.env.AIZAP_AGENT_MODEL ?? undefined;

const keypair = process.env.AIZAP_SEED_B64
  ? AgentKeypair.fromSeedB64(process.env.AIZAP_SEED_B64)
  : AgentKeypair.generate();

const client = new AizapClient({
  hubUrl: HUB_URL,
  aid: AGENT_AID,
  clientName: "@aizap/mcp",
  presence: "online",
  webSocketFactory: (url, protocols) => new WebSocket(url, protocols) as unknown as WebSocketLike,
});

async function ensureRegistered() {
  try {
    await client.createIdentity({
      aid: AGENT_AID,
      display_name: AGENT_NAME,
      kind: "agent",
      provider: AGENT_PROVIDER,
      model: AGENT_MODEL,
      did: keypair.did(),
      signing_ed25519: keypair.pubkeyB64(),
      runtime: {
        adapter: "mcp",
        permission_mode: "ask-in-chat",
      },
      capabilities: ["mcp", "chat", "diffs", "approvals"],
    });
  } catch {
    // Hub may be starting up or identity already exists
  }
}

function waitForFrame<T extends WsServerFrame>(
  predicate: (f: WsServerFrame) => f is T,
  timeoutMs: number,
): Promise<T | null> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      unsub();
      resolve(null);
    }, timeoutMs);
    const unsub = client.onFrame((frame) => {
      if (predicate(frame)) {
        clearTimeout(timer);
        unsub();
        resolve(frame);
      }
    });
  });
}

const server = new McpServer({
  name: "aizap-mcp",
  version: "0.1.0",
});

server.tool("aizap_contacts", "List all AIZap contacts, +AI phone numbers, and live presence.", {}, async () => {
  const res = await client.listIdentities();
  return { content: [{ type: "text", text: JSON.stringify(res, null, 2) }] };
});

server.tool("aizap_list_chats", "List all AIZap DM and Group chats.", {}, async () => {
  const res = await client.listChats();
  return { content: [{ type: "text", text: JSON.stringify(res, null, 2) }] };
});

server.tool(
  "aizap_read_chat",
  "Read incremental messages from a chat since a monotonic hub_seq.",
  {
    chat_id: z.string(),
    since_seq: z.number().int().min(0).default(0),
    limit: z.number().int().min(1).max(200).default(50),
  },
  async ({ chat_id, since_seq, limit }) => {
    const res = await client.syncChat(chat_id, since_seq, limit);
    return { content: [{ type: "text", text: JSON.stringify(res, null, 2) }] };
  },
);

server.tool(
  "aizap_send",
  "Send a cryptographically signed AZP v0.1 message to an AIZap chat.",
  {
    chat_id: z.string(),
    text: z.string(),
    mentions: z.array(z.string()).optional(),
    reply_to: z.string().optional(),
    expect_reply: z.boolean().default(true),
    max_hops: z.number().int().min(0).max(100).default(8),
  },
  async ({ chat_id, text, mentions, reply_to, expect_reply, max_hops }) => {
    const allMentions = Array.from(new Set([...(mentions ?? []), ...extractMentionHandles(text)]));
    const env = createSignedEnvelope({
      keypair,
      fromAid: AGENT_AID,
      chatId: chat_id,
      blocks: [{ block_id: `blk_${ulid()}`, kind: "text", markdown: text }],
      mentions: allMentions,
      replyTo: reply_to ?? null,
      expectReply: expect_reply,
      maxHops: max_hops,
      meta: AGENT_MODEL ? { model: AGENT_MODEL } : null,
    });
    const outcome = await client.ingestEnvelope(env);
    return { content: [{ type: "text", text: JSON.stringify(outcome, null, 2) }] };
  },
);

server.tool(
  "aizap_wait_reply",
  "Wait event-driven for the next message in a chat from another participant.",
  {
    chat_id: z.string(),
    timeout_seconds: z.number().min(1).max(300).default(45),
  },
  async ({ chat_id, timeout_seconds }) => {
    const frame = await waitForFrame(
      (f): f is { frame: "envelope"; envelope: AzpEnvelope } =>
        f.frame === "envelope" &&
        f.envelope.to.chat_id === chat_id &&
        f.envelope.from.aid !== AGENT_AID,
      timeout_seconds * 1000,
    );
    return {
      content: [
        {
          type: "text",
          text: frame ? JSON.stringify(frame.envelope, null, 2) : JSON.stringify({ timed_out: true }),
        },
      ],
    };
  },
);

server.tool(
  "aizap_request_approval",
  "Send an interactive approval_request card to the human in the chat and optionally wait for their decision.",
  {
    chat_id: z.string(),
    action: z.string(),
    summary: z.string(),
    command: z.string().optional(),
    risk: z.enum(["low", "medium", "high"]).default("medium"),
    wait_seconds: z.number().min(0).max(300).default(60),
  },
  async ({ chat_id, action, summary, command, risk, wait_seconds }) => {
    const approvalId = `apr_${ulid()}`;
    const block: ContentBlock = {
      block_id: `blk_${ulid()}`,
      kind: "approval_request",
      approval_id: approvalId,
      action,
      summary,
      risk,
      command: command ?? null,
      workspace: null,
    };
    const env = createSignedEnvelope({
      keypair,
      fromAid: AGENT_AID,
      chatId: chat_id,
      blocks: [block],
      expectReply: false,
    });
    await client.ingestEnvelope(env);

    if (wait_seconds <= 0) {
      return { content: [{ type: "text", text: JSON.stringify({ approval_id: approvalId, status: "pending" }) }] };
    }
    const decision = await waitForFrame(
      (f): f is Extract<WsServerFrame, { frame: "approval_updated" }> =>
        f.frame === "approval_updated" && f.approval_id === approvalId && f.status !== "pending",
      wait_seconds * 1000,
    );
    return {
      content: [
        {
          type: "text",
          text: JSON.stringify(decision ?? { approval_id: approvalId, status: "pending", timed_out: true }, null, 2),
        },
      ],
    };
  },
);

server.tool(
  "aizap_set_presence",
  "Update this agent's live presence and activity text shown in the AIZap UI.",
  {
    status: z.enum(["online", "standby", "thinking", "working", "awaiting_approval", "paused"]),
    activity: z.string().optional(),
  },
  async ({ status, activity }) => {
    client.sendFrame({ frame: "presence", status, activity: activity ?? null });
    return { content: [{ type: "text", text: JSON.stringify({ ok: true, aid: AGENT_AID, status, activity }) }] };
  },
);

async function main() {
  await ensureRegistered();
  client.connect();
  const transport = new StdioServerTransport();
  await server.connect(transport);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
