# Responses to Messages conversion

**Authority**: This document owns the finite wire mapping for the
`responses → messages` conversion pair. The
[protocol-conversion contract](../spec.md) owns declaration, validation,
publication, dispatch, failures, and evidence. The
[StepFun contract](../../integrations/stepfun-token-plan/spec.md) owns that
service's Messages operation, plan, and client boundaries.

This contract is stateless: one Responses request becomes one Messages request,
and the Messages response becomes one Responses response or stream. No request or
response is retained for a later turn.

Documented evidence was consulted on 2026-12-10 from the
[OpenAI Responses reference](https://developers.openai.com/api/reference/resources/responses/streaming-events),
the Anthropic [Messages streaming](https://platform.claude.com/docs/en/build-with-claude/streaming),
[tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/overview),
[stop reasons](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons),
and [errors](https://platform.claude.com/docs/en/api/errors) references, and the
[StepFun Messages reference](https://platform.stepfun.com/docs/zh/api-reference/chat/messages-create.md).
That documentation is not runtime qualification.

## Direction and lifecycle

```mermaid
sequenceDiagram
    participant C as Responses client
    participant G as tmax gateway
    participant U as Messages upstream
    C->>G: POST /v1/responses (full input, store false)
    G->>U: POST /v1/messages (system, messages, tools, max_tokens)
    U-->>G: Messages response or SSE events
    G-->>C: Responses body or synthesized SSE events
```

The Gateway selects a concrete model and authorization before applying this
contract. The request's public model ID remains the caller-facing identity; only
the upstream request body carries the exact upstream model ID.

## Request top-level fields

| Responses field | Requirement | Messages result |
| --- | --- | --- |
| `model` | Required; resolved locally before conversion | Upstream body uses the selected exact upstream model ID. |
| `input` | Required; string or nonempty item array | System collection and messages below. |
| `instructions` | Optional string or null | First `system` text block. |
| `tools` | Optional array | Function tools only; other types rejected. |
| `tool_choice` | Optional `auto`, `none`, `required`, or one function reference | `auto`, `none`, `any`, or `tool` with `name`. |
| `parallel_tool_calls` | Optional boolean | With tools present, `false` sets `disable_parallel_tool_use` on the mapped tool choice, or adds `{"type":"auto","disable_parallel_tool_use":true}` when no choice is supplied; it adds nothing with `tool_choice: none`, and `true` or absent adds nothing. Without tools it is ignored. |
| `max_output_tokens` | Optional positive integer | `max_tokens`; when omitted, the selected model's declared output capacity; see below. |
| `temperature` | Optional number | `temperature` unchanged; the upstream decides its range. |
| `top_p` | Optional number | `top_p` unchanged; the upstream decides its range. |
| `stop` | Optional string or string array | `stop_sequences`; a string becomes a one-element array. |
| `stream` | Optional boolean, default false | `stream` with the same value. |
| `store` | Must be `false` | No field; any other value is rejected. |
| `reasoning` | Optional object | `effort` maps to `output_config.effort`; `none`/`off` omit that control; `summary` is discarded. |
| `include` | Optional array | Only `reasoning.encrypted_content` is accepted and discarded. |
| `prompt_cache_key` | Optional string | Discarded operational hint. |
| `prompt_cache_retention` | Optional string | Discarded operational hint. |
| `service_tier` | Absent or `auto` only | Discarded; any other value is rejected. |
| `metadata` | Absent or empty object only | Nonempty metadata is rejected; nothing is written. |
| `text` | Absent or `{"format":{"type":"text"}}` | No field; any other format is rejected. |
| Any other field | Not accepted | Reject with the field path. |

Messages requires `max_tokens`. A supplied `max_output_tokens` maps unchanged.
When the caller omits it, conversion writes the selected model's effective
declared output limit as the required structural value and records that source.
It never overrides, caps, or compares a supplied value with capacity. When no
positive output limit is declared, the request is rejected; conversion does not
invent a default.

This substitution can allow the model's maximum output, which may be longer or
costlier than a client's own default. A caller that wants a smaller budget must
supply `max_output_tokens`. The record names `model_capacity` as the source so
the substitution is never mistaken for a caller request.

The Responses output budget and the Messages `max_tokens` do not count the same
tokens. The pair preserves the caller's number; it does not scale, clamp, or
compare it with model limits. This is a declared cross-protocol semantic
difference, not an inferred equivalence.

Request construction uses the resolved Messages endpoint and its declared
creation operation, the Provider's configured credential handoff, a JSON content
type, and the target protocol's required version header. Responses-specific
caller headers are not copied; protocol-neutral identity headers follow the
existing forwarding rules, and the Gateway fabricates no client identity.

## Input items

| Responses item | Requirement | Messages representation |
| --- | --- | --- |
| `message` | `role` is `user`, `assistant`, `system`, or `developer`; `content` is one of the accepted content forms; `id`, `status`, and `phase` are response-echo metadata | Message text blocks, or leading system blocks for `system`/`developer`. |
| `function_call` | `call_id`, `name`, and JSON-string `arguments`; `id` and `status` are response-echo metadata | Assistant `tool_use` block; `call_id` becomes `id`; arguments become the `input` object. An empty or whitespace-only argument string becomes `{}`; malformed JSON or a non-object value is rejected. |
| `function_call_output` | `call_id` and string or accepted content-part `output`; `id` and `status` are response-echo metadata | User `tool_result` block; `call_id` becomes `tool_use_id`. A string becomes the block's text; an array uses only text and image parts, and another part is rejected. |
| `reasoning` | Any well-formed reasoning item | Discarded; no content is forwarded. See [Declared discards](#declared-discards). |
| Any other item type | Not accepted | Reject with the item type field path. |

### Content parts

A message `content` string becomes one text block. An array uses these parts:

| Responses content part | Messages block |
| --- | --- |
| `input_text` | `{"type":"text","text":...}` |
| `output_text` with an absent or empty `annotations` array | `{"type":"text","text":...}` |
| `input_image` with a base64 data URL | `{"type":"image","source":{"type":"base64","media_type":...,"data":...}}` |
| `input_image` with an HTTP(S) URL | Image URL source; the upstream decides whether that source is accepted |
| `input_file`, `input_audio`, `refusal`, nonempty `annotations`, or any other part | Reject with the part type field path. |

An image's `detail` value has no Messages equivalent and is discarded. The
Gateway does not fetch a remote image, decode it, or change its media type.

### System and message assembly

1. `instructions`, then each leading `system` or `developer` message content,
   become ordered `system` text blocks. A `developer` role becomes `system`; the
   role distinction is a declared loss.
2. Any `system` or `developer` message after the first user or assistant item is
   rejected: moving it would change instruction order.
3. Text, image, tool-use, and tool-result blocks attach to their roles in input
   order. Adjacent same-role items are merged into one Messages message without
   changing block order, except that a tool-result group stays in its own user
   message; an ordinary user text item adjacent to a result group is rejected
   rather than merged into it.
4. The first non-system message must be `user`. An assistant-first or empty
   message sequence is rejected as structurally invalid.
5. Empty text content is rejected; the pair does not invent placeholder text.

A `function_call_output` must match a preceding `function_call` with the same
`call_id` in the same request, and every `function_call` in the supplied history
must have a result. These are structural checks, not permission to repair the
history. The same `call_id` pairs in the next request because the client resends
full history; the Gateway holds no pairing state.

Each result group must occupy its own user message immediately after the
assistant message that contains its `tool_use` blocks. Multiple results for one
assistant turn belong to that one user message, with the same order as the calls.
A result group must not contain ordinary user text, a duplicate `call_id`, a
result for an earlier turn, or an intervening assistant message. A call without
a result in the supplied history, or a result without its call, is a local
rejection. The pair never reorders or repairs the exchange.

### Tool definitions

| Responses `tools` entry | Messages result |
| --- | --- |
| `{"type":"function","name","description"?, "parameters"?}` | `{"name","description"?,"input_schema"}`; `parameters` becomes `input_schema`. |
| Function without `parameters` | `input_schema: {"type":"object"}`; absence means no declared parameters. |
| Function with non-object `parameters` | Reject. |
| `strict: false` or absent | Ignored; it is the default non-strict behavior. |
| `strict: true` | Reject; Messages has no equivalent strict-schema mode. |
| `custom`, `web_search`, `file_search`, `computer`, `code_interpreter`, or another built-in | Reject; same-named target tools do not establish equivalent behavior or output. |

Tool names and descriptions are preserved. An empty tools array is omitted from
the upstream body. `tool_choice` referencing a tool that is not declared is
rejected.

## Parameters and reasoning

- `temperature`, `top_p`, `stop`, and `stream` are forwarded under the adjacent
  Messages control. Conversion never clamps a caller value.
- A present `reasoning.effort` is resolved under
  [request parameters](../../model-routing/spec.md#request-parameters) for the
  **request protocol** and written to `output_config.effort`. A fixed candidate
  effort or explicit model map resolves first; otherwise the supplied value is
  written unchanged. The upstream decides whether the value is acceptable.
- After fixed and map resolution, the values `none` and `off` request disabled
  reasoning, which the Messages target has no disable control for. The pair omits
  `output_config` and does not add a thinking control; the provider's default
  effort applies. An explicit fixed or mapped value is never overridden by this
  omission. This is a declared loss, not an assertion that the provider will not
  reason.
- A nonstring `reasoning.effort`, an unknown member inside `reasoning`, or a
  `reasoning` value that is not an object is rejected.
- `reasoning.summary` is discarded: Messages exposes no equivalent summary, and
  the pair does not fabricate reasoning items.
- The resolved effort is written only as defined by this pair. It does not enable
  `thinking`, a thinking budget, a thinking toggle, or any other control.
- An upstream that requires its own thinking or signature blocks to be replayed
  on a later turn cannot be served with reasoning enabled through this pair; the
  conversion does not fabricate or retain those blocks.

## Declared discards

These fields are the complete discard list for this pair. Any other unsupported
field is rejected.

| Discarded field | Why it cannot be forwarded | Observable effect and limit |
| --- | --- | --- |
| `prompt_cache_key`, `prompt_cache_retention` | The target has its own automatic prefix-cache behavior and no matching affinity key or retention selector. | Cache hit locality and cache lifetime may differ; text, tools, stop conditions, and authentication do not change. |
| `service_tier: "auto"` | `auto` requests no explicit upstream tier; Messages has no tier selector. | The provider's own default serving behavior applies. Any other tier value is rejected rather than discarded. |
| `reasoning.summary` | A summary is not the target's native reasoning content; the pair does not synthesize one. | No reasoning summary items are emitted; the client continues without them. |
| `reasoning.effort: "none"` or `"off"` | The target has no disabled-reasoning control; the pair cannot express "off". | No `output_config` is written; the provider's default effort applies. A client that requires disabled reasoning is incompatible. |
| `include: ["reasoning.encrypted_content"]` | Encrypted reasoning material is provider-bound and cannot be produced or replayed across the pair. | No reasoning items carry encrypted content; clients that require it remain incompatible. |
| `input_image.detail` | Messages has no equivalent detail selector. | The upstream's own image handling applies. |
| Function `strict: false`/absent | It expresses the default non-strict behavior and has no wire field. | A `true` request is rejected, not discarded. |
| Message or item `id`/`status` echo fields | They describe an earlier response object, not request content. | They do not affect the upstream request. |
| Message `phase` | It is a client display/conversation-phase hint with no Messages equivalent. | It does not affect text, tools, or stop conditions. |
| `output_text.annotations: []` | An empty annotation list carries no citation content. | It is ignored; nonempty annotations are rejected rather than discarded. |

Discarding a field is not permission to discard unknown extension objects. A
pair field that changes text, tools, stop conditions, authentication, or provider
identity must be mapped or rejected.

## Rejected request conditions

| Condition | Reason code |
| --- | --- |
| Unknown top-level field or item field | `conversion_unsupported_field` |
| Unsupported tool type, content part, role placement, or tool-choice shape | `conversion_unsupported_value` |
| `store` absent/`true`, `background`, `previous_response_id`, `conversation`, `truncation`, `prompt`, `max_tool_calls`, `top_logprobs`, `safety_identifier`, `user`, `stream_options`, or another state/resource field | `conversion_unsupported_field` |
| Missing `max_output_tokens` and no positive declared output capacity | `conversion_required_field_missing` |
| Non-positive or non-integer `max_output_tokens` | `conversion_unsupported_value` |
| Invalid JSON arguments, unpaired tool call/result, assistant-first sequence, or empty content | `conversion_input_invalid` |
| Any local request rejection | HTTP 400 in the Gateway's local error shape; no upstream contact, candidate replacement, or fallback |

The error names the safe field path and the stable reason code. It does not echo
the caller's value, upstream error body, or credential.

## Response mapping

A Messages response body or stream becomes one Responses response.

| Responses output | Messages source | Notes |
| --- | --- | --- |
| `id`, `object: "response"`, `created_at` | Locally synthesized | Response-local and non-resumable; never accepted as input. |
| `model` | Requested public model ID | The upstream model ID remains diagnostic evidence. |
| `status` | Derived from `stop_reason` | `completed`, `incomplete`, or `failed`. |
| Message item (`output_text`) | Consecutive `text` blocks | Separate items when text resumes after a tool call; annotations are empty. |
| Function-call item | `tool_use` block | Call ID preserved; item ID synthesized; `arguments` is the serialized input object. |
| Thinking or redacted-thinking block | No Responses item | Not exposed; no summary, signature, or encrypted content is synthesized. |
| Unknown block or server-tool result | Not representable | Terminal failure, not a fabricated item. |
| `usage` | Messages usage counters | See [Usage](#usage). |
| `error` | Messages error event or unrepresentable stop | Present only for `failed`. |

### Stop reasons

| Messages `stop_reason` | Responses status |
| --- | --- |
| `end_turn`, `stop_sequence` | `completed` |
| `tool_use` | `completed` with function-call items; a tool-use stop with no function-call item fails instead. |
| `max_tokens` | `incomplete` with `incomplete_details.reason: "max_output_tokens"` |
| `refusal`, `pause_turn`, or any unknown value | `failed` with `error.code: "upstream_stop_reason_unsupported"` |

`pause_turn` is not resumed: resumption needs upstream state the Gateway does not
retain. `refusal` is not rendered as a successful empty answer. Neither becomes a
completed response.

A response with no representable output item and a `completed` status is still a
completed response; the pair does not add placeholder content.

## Streaming events

The Gateway emits Responses semantic events; it does not forward Messages event
names, `[DONE]`, or an untyped byte stream.

A streaming success uses HTTP 200 and `text/event-stream`; a non-streaming
success uses HTTP 200 and `application/json`. The terminal event is sent before
the streaming body closes.

| Messages event | Responses events |
| --- | --- |
| Stream accepted, before content | `response.created`, `response.in_progress` |
| `message_start` | No additional event; capture initial usage. |
| `content_block_start` (`text`) | Open or continue a message item: `response.output_item.added` when needed, `response.content_part.added`. |
| `content_block_start` (`tool_use`) | Close an open message item, then `response.output_item.added` for the function call. |
| `content_block_start` (`thinking`/`redacted_thinking`) | No event; the block is not exposed. |
| `content_block_delta` (`text_delta`) | `response.output_text.delta` |
| `content_block_delta` (`input_json_delta`) | `response.function_call_arguments.delta` |
| `content_block_delta` (`thinking_delta`/`signature_delta`) | No event; the block is not exposed. |
| `content_block_stop` (`text`) | `response.output_text.done`, `response.content_part.done`; keep the message item open if another text block can continue it. |
| `content_block_stop` (`tool_use`) | `response.function_call_arguments.done`, `response.output_item.done`. |
| `message_delta` | No event; capture final usage and stop reason. |
| `message_stop` | Close any open item, then `response.completed`, `response.incomplete`, or `response.failed` per [Stop reasons](#stop-reasons). The terminal event carries the final response object with the completed `output` items and usage. |
| `error` | `response.failed` with the upstream error type and message. |
| `ping` | No event. |
| Unknown event, block, or delta type | `response.failed` with `error.code: "conversion_stream_invalid"`; no replay. |

Each event is one SSE `event:` line and one JSON `data:` object. The JSON `type`
repeats the event name and `sequence_number` increases monotonically. Item and
content events carry `item_id`, `output_index`, and, for message content,
`content_index`.

| Event | Additional required payload |
| --- | --- |
| `response.created`, `response.in_progress` | `response` object with `id`, `object: "response"`, `created_at`, `status`, `model`, and `output: []`. |
| `response.output_item.added` | `item`: a message item with `type`, `id`, `status: "in_progress"`, `role: "assistant"`, `content: []`; or a function-call item with `type`, `id`, `call_id`, `name`, `arguments: ""`, `status: "in_progress"`. |
| `response.content_part.added`, `response.content_part.done` | `part`: `{"type":"output_text","text":...,"annotations":[]}`. |
| `response.output_text.delta` | `delta`: text string. |
| `response.output_text.done` | `text`: the complete text of that content part. |
| `response.function_call_arguments.delta` | `delta`: partial JSON string. |
| `response.function_call_arguments.done` | `arguments`: the complete JSON string. |
| `response.output_item.done` | `item`: the completed message or function-call item with `status: "completed"`. |
| `response.completed`, `response.incomplete`, `response.failed` | `response`: final object with `status`, `output`, `usage`, plus `incomplete_details` or `error` where applicable. |

Sequence invariants:

- `sequence_number` increases monotonically from the first emitted event.
- `output_index` is monotonic across message and function-call items; slots never
  change type.
- Every delta follows a creation event for its item and content part.
- Exactly one terminal event ends the stream. No event follows it.
- An upstream end without `message_stop`, an upstream transport error, or an
  unrepresentable event after delivery becomes a failed terminal event, not a
  truncated success.
- A non-stream upstream body may be rendered as the same event sequence when the
  caller requested streaming. The source framing does not change the client-facing
  contract.
- Client cancellation closes the upstream body and ends the downstream stream
  without a success terminal.

## Usage

| Messages counter | Responses projection |
| --- | --- |
| `input_tokens` (uncached input) | Part of total `input_tokens`. |
| `cache_creation_input_tokens` | Part of total `input_tokens`; also `input_tokens_details.cache_write_tokens`. |
| `cache_read_input_tokens` | Part of total `input_tokens`; also `input_tokens_details.cached_tokens`. |
| `output_tokens` | `output_tokens`. |
| Missing counters | Omitted, not zero; `total_tokens` is present only when input and output totals are both known. |
| Reasoning-token detail | Absent; Messages does not report it and the pair does not invent it. |

The client-facing projection reports total processed input plus known cache
details. The usage ledger separately retains the upstream protocol's exclusive
counters under the [usage contract](../../usage-analytics/spec.md#usage-records);
it does not reuse the projection.

## Errors

| Upstream condition | Downstream rendering |
| --- | --- |
| Non-2xx with a recognized error object | Request protocol error envelope `{"error":{"message","type","code":null,"param":null}}` containing the upstream `message` and `type`; upstream HTTP status preserved; `retry-after` preserved. |
| Non-2xx with an unrecognized body | The same status with a neutral local message and `type: "upstream_error"`; no invented provider class. |
| HTTP 200 stream `error` event | `response.failed` with the upstream error type and message. |
| Streaming transport failure or truncation | `response.failed` after any delivered events; partial usage retained; no replay. |
| Unrepresentable stop reason or block type | `response.failed` with the pair's stable reason code. |

The Gateway does not translate `anthropic-ratelimit-*` headers into OpenAI rate
limit headers, remap 529 to another class, or infer `insufficient_quota` from a
generic 429. Alias fallback evaluates the upstream failure before this rendering.

## Capability boundary

This pair does not provide:

- server-stored conversation, response, background, file, or cache operations;
- cross-provider reasoning content, signatures, encrypted reasoning, or summaries;
- a guarantee that reasoning is disabled when the caller selects `none` or
  `off`;
- built-in or custom tool semantics beyond function tools;
- structured-output formats other than text;
- prompt-cache control, service-tier selection, or provider resource management;
- a resumable response identity; or
- byte-identical values for budgets, usage, or cache accounting across protocols.

A client that requires any of these remains incompatible with this pair and must
be rejected before dispatch or, for a response-only condition, receive the failed
terminal outcome.

## Qualification boundary

The installed DeepSeek Harness `0.2.3-alpha.2` client path sends stateless full
history with `store: false`, function tools, `reasoning.effort`, reasoning summary
requests, encrypted-reasoning includes, and cache-affinity hints, and consumes the
semantic stream events listed above. This contract accepts that request subset;
it does not yet establish a runtime-qualified model, plan, or tool round trip.

The StepFun Messages reference documents `output_config.effort`; Step 5 lists
`low`, `medium`, `high`, `xhigh`, and `max`, while Step 5 Preview and Step 3.7
Flash list `low`, `medium`, and `high`. Exact model permission, plan entitlement,
and continued tool behavior remain provider and runtime qualifications. A
successful response must not be presented as proof of those facts.
