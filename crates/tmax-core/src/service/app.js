'use strict';

// Presentation only: the operation catalog and Rust operation handlers own validation.
// No credentials or configuration snapshots are written to browser storage.
const $ = id => document.getElementById(id);
const escapeHtml = value => String(value ?? '').replace(/[&<>"']/g, char => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[char]));
const icons = {
  overview:'<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  providers:'<rect x="4" y="4" width="16" height="6" rx="2"/><rect x="4" y="14" width="16" height="6" rx="2"/><path d="M8 7h.01M8 17h.01M12 7h5M12 17h5"/>',
  models:'<path d="m12 3 9 5-9 5-9-5 9-5Zm-9 9 9 5 9-5M3 16l9 5 9-5"/>',
  agents:'<rect x="3" y="4" width="18" height="13" rx="2"/><path d="m7 8 3 3-3 3M13 14h4M8 21h8M12 17v4"/>',
  gateway:'<path d="M12 3v4m0 10v4M3 12h4m10 0h4"/><rect x="7" y="7" width="10" height="10" rx="3"/><path d="m10 12 1.5 1.5L14 11"/>',
  settings:'<path d="M4 7h16M4 17h16"/><circle cx="9" cy="7" r="3"/><circle cx="15" cy="17" r="3"/>',
  plus:'<path d="M12 5v14M5 12h14"/>',
  arrow:'<path d="M5 12h14m-5-5 5 5-5 5"/>',
  refresh:'<path d="M20 7v5h-5M4 17v-5h5M6 6a8 8 0 0 1 13 3M5 15a8 8 0 0 0 13 3"/>',
  search:'<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 5 5"/>',
  info:'<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7h.01"/>',
  key:'<circle cx="8" cy="8" r="5"/><path d="m12 12 9 9m-5-5 3-3m-6 0 3-3"/>',
  copy:'<rect x="8" y="8" width="12" height="13" rx="2"/><path d="M16 8V3H3v13h5"/>',
  check:'<path d="m5 12 4 4L19 6"/>',
  history:'<path d="M3 11a9 9 0 1 1 2 7M3 4v7h7M12 7v5l3 2"/>',
  usage:'<path d="M4 20V11m5 9V4m5 16v-6m5 6V8"/>',
};
const icon = name => `<svg viewBox="0 0 24 24" aria-hidden="true">${icons[name] || icons.info}</svg>`;
const areas = {
  overview:['总览','OVERVIEW','查看接入、模型、工具配置和网关状态。'],
  providers:['接入','PROVIDER ACCESS','管理独立上游接入的授权、模型和订阅信息。'],
  models:['模型','MODELS & ROUTING','管理接入下的模型，以及工具可选择的网关入口。'],
  agents:['编程工具','CONNECTED TOOLS','为编程工具选择模型，并应用到本地配置。'],
  gateway:['网关','LOCAL MODEL GATEWAY','配置网关、管理工具可选入口和查看请求记录。'],
  usage:['用量','USAGE ANALYTICS','查看网关观测到的用量、额度读数与证据约束的洞察。'],
};
const agentTypes = [['codex','Codex','C',''],['pi','pi','π','amber'],['omp','omp','o','purple'],['opencode','OpenCode','O','blue'],['hermes','Hermes','H','amber'],['dsh','DeepSeek Harness','D','blue']];
const integrationNames = {'deepseek':'DeepSeek','codex-subscription':'Codex 订阅','opencode-go':'OpenCode Go','kimi-code-plan-cn':'Kimi Code Plan · 中国','kimi-code-plan-global':'Kimi Code Plan · 全球','glm-coding-plan':'GLM Coding Plan','stepfun-token-plan':'StepFun Step Plan','minimax-cn-coding-plan':'MiniMax Coding Plan · 中国','minimax-coding-plan':'MiniMax Coding Plan · 全球','custom':'自定义集成'};
const protocolNames = {'responses':'Responses','chat-completions':'Chat Completions','messages':'Messages'};
const stateLabel = value => ({saved:'已保存',observed:'已获取观测',unqualified:'有效期未获保证',missing:'暂无信息',unknown:'未知',unavailable:'不可用',absent:'未配置',available:'可用',fresh:'有效',stale:'已过期',expired:'已过期',unverified:'未验证',not_verified:'未验证',configured:'已配置',ready:'已就绪',loaded:'已加载',not_applied:'尚未应用',applied:'已应用',applied_reload_pending:'已应用，重新打开工具后生效',write_pending:'写入进行中',recovery_required:'写入未完成，需要恢复',restored_reload_pending:'已恢复，重新打开工具后生效',incomplete:'待完善',complete:'已完整配置',unchanged:'无变化',mismatch:'与当前配置不一致',matches:'与配置一致',drifted:'存在外部修改',awaiting_native_reload:'等待工具重新加载'}[value] || '未知');
const quotaSourceNames={go_usage_api:'OpenCode Go 用量接口',kimi_usage_api:'Kimi 用量接口',glm_monitor_api:'GLM 监控接口',stepfun_usage_api:'StepFun 用量接口',minimax_plan_remains_api:'MiniMax 用量接口',official_balance_api:'账户余额接口',official_models_api:'模型目录接口'};
const quotaNotes={percent_consumed_floored:'百分比为已用值并向下取整，不能据此反推精确剩余额度。',counters_unit_unqualified:'计数单位未公布，不能当作请求数或 token 数。',usage_and_limits_may_overlap:'接口同时返回 usage 与 limits，二者可能描述同一额度，这里不作相加。',fields_unqualified:'字段含义、单位枚举与时间编码尚未确认，按供应商原值展示。',status_enums_unqualified:'状态码含义尚未确认，不能据此推断额度可用或已耗尽。',credit_not_tokens:'Credit 不是原始 token 数或请求次数；重置与到期含义待确认。'};
const quotaWindows={interval:'当前窗口',weekly:'周窗口'};
const pad2 = value => String(value).padStart(2,'0');
const quotaTime = value => { const date = value==null?null:new Date(value); if(!date || Number.isNaN(date.getTime())) return '时间无法解析'; const year=date.getFullYear()===new Date().getFullYear()?'':`${date.getFullYear()}-`; return `${year}${pad2(date.getMonth()+1)}-${pad2(date.getDate())} ${pad2(date.getHours())}:${pad2(date.getMinutes())}`; };
const quotaGroup = value => { const number=Number(value); return Number.isSafeInteger(number)?number.toLocaleString('zh-CN'):String(value); };
const quotaLabel = label => {
  if (!label) return '额度';
  if (label.key==='rolling') return '滚动窗口';
  if (label.key==='weekly') return '本周';
  if (label.key==='monthly') return '本月';
  if (label.key==='weekly_allowance') return '周额度';
  if (label.key==='duration') {
    const unit=label.unit==='TIME_UNIT_MINUTE'?'分钟':label.unit==='TIME_UNIT_HOUR'?'小时':label.unit==='TIME_UNIT_DAY'?'天':label.unit || '时间单位未公布';
    return label.duration==null?`窗口（${unit}）`:`每 ${label.duration} ${unit}`;
  }
  if (label.key==='bucket') {
    const name=label.name==='general'?'通用':label.name==='video'?'视频':label.name || '额度';
    return `${name} · ${quotaWindows[label.window] || '窗口'}`;
  }
  if (label.key==='limit') return `${label.type || '限制'} · unit ${label.unit ?? '?'} · number ${label.number ?? '?'}`;
  if (label.key==='credit') return label.kind ? `Credit · ${label.kind==='subscription'?'订阅额度':label.kind}` : 'Credit';
  return '额度';
};
const quotaValue = row => {
  const counters=row.counters || {};
  if (row.basis==='consumed_percent') {
    const base=row.percent==null?'已用百分比未知':`已用 ${row.percent}%`;
    return counters.remaining!=null ? `${base} · 剩余 ${counters.remaining}` : base;
  }
  if (row.basis==='remaining_percent') return row.percent==null?'剩余百分比未知':`剩余 ${row.percent}%`;
  if (row.basis==='credit') {
    if (counters.remaining!=null && counters.total!=null) {
      const remaining=Number(counters.remaining), total=Number(counters.total);
      const ratio=Number.isFinite(remaining) && Number.isFinite(total) && total>0 ? `（约 ${(remaining/total*100).toFixed(2)}%）` : '';
      return `剩余 ${quotaGroup(counters.remaining)} / ${quotaGroup(counters.total)}${ratio}`;
    }
    return `剩余 ${counters.remaining ?? '未知'}`;
  }
  if (counters.limit!=null && counters.remaining!=null) return `剩余 ${counters.remaining} / ${counters.limit}`;
  if (counters.remaining!=null) return `剩余 ${counters.remaining}`;
  if (counters.used!=null) return `已用 ${counters.used}`;
  const parts=Object.entries(counters).map(([key,value])=>`${key} ${value}`);
  return parts.length ? parts.join(' · ') : '读数未知';
};
const quotaReset = reset => {
  if (!reset || reset.kind==='absent') return '未返回重置时间';
  if (reset.kind==='announced') return `供应商公告重置 ${quotaTime(reset.at)}`;
  if (reset.kind==='provider_timestamp') return `供应商报告重置 ${quotaTime(reset.at)}`;
  if (reset.kind==='window_end') return `窗口结束 ${quotaTime(reset.raw)}（毫秒换算）`;
  if (reset.kind==='unqualified_epoch_millis') return `若按 Unix 毫秒解释 ${quotaTime(reset.raw)}（含义待确认）`;
  return '重置含义待确认';
};
const quotaStatus = observation => {
  if (!observation) return '尚无额度观测';
  const attempt=observation.latest_attempt;
  const suffix=observation.freshness?.state==='unqualified'?'；供应商未提供有效期保证':'';
  if (observation.fact) {
    const when=quotaTime(observation.fact.observed_at);
    const failed=attempt?.outcome==='failed' || attempt?.outcome==='unavailable';
    return (failed ? `最近查询未成功，以下保留 ${when} 的记录` : `已获取 · ${when} 读取`) + suffix;
  }
  if (attempt?.outcome==='unavailable') return attempt.reason_code==='unsupported_source'?'此接入没有支持的额度查询源':'本次查询不可用，暂无保留记录';
  if (attempt?.outcome==='failed') return '最近查询失败，暂无保留记录';
  return '尚无额度观测';
};
const quotaSummaryStatus = observation => {
  if (!observation) return '尚无额度观测';
  if (observation.observed_at) return observation.last_attempt_outcome==='failed' ? `最近查询失败 · 保留 ${quotaTime(observation.observed_at)} 记录` : `已获取 · ${quotaTime(observation.observed_at)}`;
  if (observation.last_attempt_outcome==='unavailable') return observation.last_attempt_reason_code==='unsupported_source'?'没有支持的查询源':'查询不可用';
  if (observation.last_attempt_outcome==='failed') return '最近查询失败';
  return '尚无额度观测';
};
const quotaStatusText = row => row.status==null || row.status==='ok' ? '' : row.status==='rate-limited' ? '已限流' : `状态码 ${String(row.status)}（未解释）`;
const quotaRow = row => `<div class="quota-row"><div class="quota-row-main"><span class="quota-row-label">${escapeHtml(quotaLabel(row.label))}</span><strong class="quota-row-value">${escapeHtml(quotaValue(row))}</strong></div><div class="quota-row-meta">${row.reset?`<span>${escapeHtml(quotaReset(row.reset))}</span>`:''}${row.expiry?`<span>Credit 到期 ${escapeHtml(quotaTime(row.expiry.raw))}（毫秒换算）</span>`:''}${quotaStatusText(row)?`<span>${escapeHtml(quotaStatusText(row))}</span>`:''}</div></div>`;
const quotaCard = observation => {
  const rows=observation?.display?.rows || [];
  if (rows.length) {
    const shown=rows.slice(0,3).map(row=>`<div class="quota-mini-row"><span>${escapeHtml(quotaLabel(row.label))}</span><strong>${escapeHtml(quotaValue(row))}${quotaStatusText(row)?` · ${escapeHtml(quotaStatusText(row))}`:''}</strong></div>`).join('');
    return `<div class="quota-mini">${shown}${rows.length>3?`<p>另有 ${rows.length-3} 项，见接入详情</p>`:''}</div>`;
  }
  return `<div class="quota-mini"><div class="quota-mini-row"><span>额度</span><strong>${escapeHtml(quotaSummaryStatus(observation))}</strong></div></div>`;
};
const quotaSupported = billing => Boolean(billing?.kind) && billing.kind!=='unknown';
function quotaSection(data,id,mode='detail') {
  const observation=(data.observations?.observations || []).find(o=>o.scope==='quota');
  const billing=data.observations?.billing;
  const display=billing?.display;
  const rows=display?.rows || [];
  const sourceName=observation?.source ? (quotaSourceNames[observation.source] || observation.source) : null;
  const plan=display?.plan;
  const planLine=plan && (plan.name || plan.level || plan.expires_at_ms!=null)
    ? `<p class="quota-plan">${plan.name?`接口报告的计划：<strong>${escapeHtml(plan.name)}</strong>`:''}${plan.level?`${plan.name?' · ':''}接口报告等级：<strong>${escapeHtml(plan.level)}</strong>`:''}${plan.expires_at_ms!=null?`${plan.name||plan.level?' · ':''}计划到期（若按毫秒）：${escapeHtml(quotaTime(plan.expires_at_ms))}`:''}</p>`
    : '';
  const table=rows.length
    ? `<div class="quota-table">${rows.map(quotaRow).join('')}</div>`
    : `<p class="muted">${quotaSupported(billing)?(observation?.state==='observed'?'接口已返回额度记录，但当前来源没有可展示的订阅窗口。':'尚无额度观测。查询后显示接口返回的窗口、数值与重置信息。'):'没有可展示的额度窗口。'}</p>`;
  const notes=(display?.notes || []).map(code=>quotaNotes[code]).filter(Boolean);
  const supported=quotaSupported(billing);
  const actions=mode==='query'
    ? (supported?`<div class="actions"><button type="button" class="btn primary" id="quota-run">${icon('refresh')}查询上游额度</button></div>`:'')
    : `<div class="actions">${supported?button('查询额度','provider-quota',id,'small','refresh'):''}${button('登记额度输入','provider-input',id,'small')}</div>`;
  return `<h3 class="subheading">额度</h3>${notice('额度未知不代表额度为零；只显示已获取的信息，不自动请求上游。')}<p class="quota-status">${escapeHtml(quotaStatus(observation))}${sourceName?` · 来源 ${escapeHtml(sourceName)}`:''}</p>${planLine}${table}${notes.length?`<ul class="quota-notes">${notes.map(note=>`<li>${escapeHtml(note)}</li>`).join('')}</ul>`:''}<p class="quota-hint">${rows.length?'时间均为本机时区；重置为供应商报告值，不代表已经完成。':''}</p>${billing?.dashboard?`<p class="quota-dashboard"><a href="${escapeHtml(billing.dashboard)}" target="_blank" rel="noreferrer">在供应商控制台核对</a></p>`:''}${actions}`;
}

const state = {area:'overview', catalog:[], config:null, providers:[], models:[], agents:[], runtime:null, integrations:[], errors:[], revision:null, loaded:false, generation:0, modelKind:'concrete', query:'', busy:false, dialogGeneration:0, usagePeriod:'today', usageBreakdown:'provider', usage:null, usageError:null, usageRequest:0, usageBreakdownRequest:0, usageInsightsRequest:0};
let toastTimer;
let revealGeneration=0;
const badge = (text, tone='') => `<span class="badge ${tone}">${escapeHtml(text)}</span>`;
const button = (label, action, id='', variant='', glyph='', aria='') => `<button type="button" class="btn ${variant}" data-action="${escapeHtml(action)}" data-id="${escapeHtml(id)}"${aria?` aria-label="${escapeHtml(aria)}"`:''}>${glyph ? icon(glyph) : ''}${escapeHtml(label)}</button>`;
const fact = (label, value) => `<div class="fact"><span>${escapeHtml(label)}</span><span>${escapeHtml(value ?? '未知')}</span></div>`;
const notice = (message, tone='') => `<div class="notice ${tone}">${icon('info')}<div>${message}</div></div>`;
const detail = (value, label='查看技术详情') => `<details><summary>${escapeHtml(label)}</summary><pre>${escapeHtml(JSON.stringify(value, null, 2))}</pre></details>`;
const panel = (title, subtitle, body, action='') => `<section class="panel"><div class="panel-header"><div><h2>${title}</h2>${subtitle ? `<p>${subtitle}</p>` : ''}</div>${action}</div><div class="panel-body">${body}</div></section>`;
const empty = (title, message, action='', glyph='models', compact=false) => `<div class="empty ${compact?'compact':''}"><div class="empty-icon">${icon(glyph)}</div><h3>${title}</h3><p>${message}</p>${action}</div>`;
const providerName = id => state.config?.providers?.[id]?.overrides?.name || id;
const serviceName = p => integrationNames[p?.integration] || p?.integration || p?.metadata || '未指定集成类型';
const dateValue = value => typeof value === 'string' ? value : value?.$__toml_private_datetime || null;
const modelConfig = id => { const slash=id.indexOf('/'); return state.config?.providers?.[id.slice(0,slash)]?.models?.[id.slice(slash+1)]; };
const modelAlias = id => (state.config?.model_aliases || []).find(a => a.id === id) || null;
const aliasProtocol = id => modelAlias(id)?.protocols?.[0] || '';
const isSuccess = response => response?.exit_code === 0 && ['success','dry_run'].includes(response.body?.status);

// Gateway entries are the existing model aliases, presented as the names a
// client or Agent target can select. The helpers below are presentation only:
// the Rust operation handlers own route validation, naming, and persistence.
const gatewayStatus = () => {
  const configured=Boolean(state.config?.gateway);
  const known=Boolean(state.runtime);
  const inference=state.runtime?.daemon?.inference;
  const running=inference?.state==='running';
  const ready=state.runtime?.gateway?.ready===true;
  return {configured,known,running,ready,state:!configured?'unconfigured':!known?'unknown':!running?'stopped':ready?'ready':'starting'};
};
const rawModelCount = () => (state.models || []).filter(model=>{
  if(model.kind!=='concrete' || !model.enabled || !(model.published_protocols || []).length) return false;
  const providerId=model.id.split('/')[0];
  const provider=state.providers?.find(item=>item.id===providerId);
  return provider !== undefined && provider.authentication !== 'not_configured';
}).length;
const entriesForModel = modelId => (state.config?.model_aliases || []).filter(alias => Array.isArray(alias.candidates) && alias.candidates.includes(modelId));
const entrySources = alias => Array.isArray(alias?.candidates) ? alias.candidates : [];
const routeUsage = routeId => {
  const found=[];
  for(const [target,config] of Object.entries(state.config?.agents || {})) {
    for(const [entry,source] of Object.entries(config?.providers || {})) {
      if(source?.provider==='tmax' && Array.isArray(source.models) && source.models.some(model=>model?.id===routeId)) found.push({target,entry});
    }
  }
  return found;
};
const entryBlockers = alias => {
  const blockers=[];
  for(const candidate of entrySources(alias)) {
    const slash=candidate.indexOf('/');
    const providerId=slash<0?candidate:candidate.slice(0,slash);
    const modelId=slash<0?'':candidate.slice(slash+1);
    const provider=state.config?.providers?.[providerId];
    const model=provider?.models?.[modelId];
    const row=(state.models || []).find(item=>item.kind==='concrete' && item.id===candidate);
    if(!provider || !model) blockers.push(`${candidate} 已不存在`);
    else if(provider.enabled===false || model.enabled===false) blockers.push(`${candidate} 已停用`);
    else if(state.providers?.find(item=>item.id===providerId)?.authentication==='not_configured') blockers.push(`${candidate} 尚未配置授权`);
    else if(row?.availability==='authentication_missing') blockers.push(`${candidate} 尚未配置授权`);
  }
  return [...new Set(blockers)];
};
function gatewayEntryState(alias) {
  if(!alias) return {label:'未创建',tone:'',next:'gateway-entry-add'};
  if(alias.enabled===false) return {label:'入口已停用',tone:'',next:'alias-edit'};
  const gateway=gatewayStatus();
  if(!gateway.configured) return {label:'等待网关配置',tone:'amber',next:'gateway-configure'};
  if(!gateway.known) return {label:'网关状态未知',tone:'amber',next:'navigate'};
  if(!gateway.running) return {label:'网关未启动',tone:'amber',next:'gateway-start'};
  if(!gateway.ready) return {label:'网关待就绪',tone:'amber',next:'gateway-start'};
  const blockers=entryBlockers(alias);
  if(blockers.length) return {label:'来源不可用',tone:'amber',next:'alias-edit',detail:blockers[0]};
  const loadedRevision=state.runtime?.gateway?.config_revision;
  if(loadedRevision && state.revision && loadedRevision!==state.revision) return {label:'网关配置待重载',tone:'amber',next:'refresh-page',detail:'网关进程还没有加载最新配置；打开网关检查或重启。'};
  const usage=routeUsage(alias.id);
  return {label:usage.length?`可连接 · ${usage.length} 个工具已配置`:'可连接',tone:'green',next:'navigate',detail:usage.length?'':'还没有工具配置使用此入口'};
}
const safeEntryName = text => String(text || '').trim().replace(/[\/\s]+/g,'-').replace(/^-+|-+$/g,'');
function suggestedEntryName(modelId) {
  const parts=String(modelId || '').split('/');
  const provider=parts.shift() || 'model';
  const bare=safeEntryName(parts.join('/') || provider);
  const aliases=state.config?.model_aliases || [];
  if(!aliases.some(alias=>alias.id===bare)) return bare;
  const prefixed=safeEntryName(`${provider}-${bare}`);
  if(!aliases.some(alias=>alias.id===prefixed)) return prefixed;
  let n=2;while(aliases.some(alias=>alias.id===`${prefixed}-${n}`))n++;
  return `${prefixed}-${n}`;
}
function gatewayEntrySection(modelId) {
  const routes=entriesForModel(modelId);
  if(!routes.length) return `<h3 class="subheading">网关入口</h3>${notice('这个模型还没有网关入口。编程工具只选择网关入口，不直接选择原始模型编号。')}<div class="actions">${button('通过网关使用','gateway-entry-add',modelId,'primary','plus')}</div>`;
  const rows=routes.map(alias=>{const status=gatewayEntryState(alias);return `<div class="list-row split"><div class="grow"><h3>${escapeHtml(alias.id)}</h3><small class="label-note">${escapeHtml(gatewayEntryState(alias).detail || status.label)}</small><div class="protocols">${(alias.protocols || []).map(protocol=>badge(protocolNames[protocol] || protocol)).join('')||badge('未声明')}</div></div><div class="actions">${button('状态与下一步','gateway-entry-status',JSON.stringify([alias.id,modelId]),'small')}${button('管理','alias-edit',JSON.stringify([alias.id]),'small soft')}</div></div>`;}).join('');
  return `<h3 class="subheading">网关入口</h3>${notice('工具里选择的是入口名，不是原始模型编号。入口不会复制模型，也不会自动修改工具配置。')}<div class="panel"><div class="panel-body">${rows}</div></div>`;
}
const entryProtocols = modelId => {
  const row=(state.models || []).find(item=>item.kind==='concrete' && item.id===modelId);
  return (row?.published_protocols || []).filter(protocol=>Object.hasOwn(protocolNames,protocol));
};


async function http(path, payload, signal) {
  let response;
  try {
    response = await fetch(path, {method:payload === undefined?'GET':'POST', credentials:'omit', cache:'no-store', signal, headers:payload === undefined?{}:{'Content-Type':'application/json'}, body:payload === undefined?undefined:JSON.stringify(payload)});
  } catch (_) { throw new Error('无法连接本地服务。请检查 tmax 是否仍在运行；如果刚提交了修改，请刷新确认结果后再操作。'); }
  const text = await response.text();
  let value;
  try { value = JSON.parse(text); }
  catch (_) { throw new Error(text === 'Gateway not configured' ? '请先配置网关，再查看共享密钥。' : `本地请求未完成（${response.status}）。${text.slice(0,200)}`); }
  if (!response.ok) throw new Error(value.error?.message || `本地请求被拒绝（${response.status}）`);
  return value;
}
async function execute(operation, operands=[], args={}, options={}) {
  const restarting=operation==='gateway restart' && !options.preview;
  const value=await http('/api/execute', {request:{command:operation.split(' '), operands, arguments:args, dry_run:!!options.preview, if_revision:options.revision ?? null}, key:options.preview?null:options.key || null});
  if (!Number.isInteger(value.exit_code) || value.body?.schema_version !== 1 || value.body?.operation !== operation || typeof value.body?.status !== 'string' || !Object.hasOwn(value.body, 'data')) throw new Error('本地服务返回了无法识别的结果，请刷新重试。');
  if (restarting && value.body.status==='pending') return waitForRestart(value.body.data.old_process_instance, value.body.data.reconnect_deadline_seconds);
  return value;
}

async function waitForRestart(previous, seconds) {
  if (!previous) throw new Error('无法确认原进程身份；请运行 tmax gateway status 检查实际状态。');
  const duration=Number.isFinite(seconds) ? seconds : (state.runtime?.supervision?.recovery?.retry_delay_seconds ?? 2)+45;
  const deadline=Date.now()+duration*1000;
  toast('重启已请求，正在等待新进程就绪；不会重复提交重启。');
  while (Date.now()<deadline) {
    let actual;
    try { actual=await http('/api/status',undefined,AbortSignal.timeout(Math.max(1,deadline-Date.now()))); } catch (_) {}
    if (actual?.daemon?.identity?.process_instance && actual.daemon.identity.process_instance!==previous) {
      if (actual.gateway?.ready===true && actual.daemon.web?.state==='running') {
        return {exit_code:0,body:{schema_version:1,operation:'gateway restart',code:'ok',status:'success',data:{...actual,restart_completion:'verified_new_process'}}};
      }
      if (['blocked','failed'].includes(actual.supervision?.state)) {
        return {exit_code:4,body:{schema_version:1,operation:'gateway restart',code:'service_readiness_failed',status:'incomplete',data:actual}};
      }
    }
    await new Promise(resolve=>setTimeout(resolve,250));
  }
  throw new Error('尚未确认新进程就绪；不要重复提交。请运行 tmax gateway status 检查阻塞原因。');
}
async function read(operation, operands=[], args={}) {
  const response = await execute(operation, operands, args);
  if (!isSuccess(response)) throw new Error(response.body?.blockers?.[0]?.message || response.body?.code || '读取失败');
  return response.body.data;
}
function toast(message) {
  clearTimeout(toastTimer); $('toast').textContent=message; $('toast').hidden=false;
  toastTimer=setTimeout(() => {$('toast').hidden=true;}, 4500);
}
async function refresh() {
  const generation=++state.generation;
  $('refresh').disabled=true; $('content').setAttribute('aria-busy','true');
  const operations=['status','config show','provider list','model list','agent list','integration list'];
  const responses=await Promise.allSettled(operations.map(op => read(op)));
  if (generation !== state.generation) return;
  state.errors=responses.flatMap((r,i) => r.status==='rejected'?[`${operations[i]}：${r.reason.message}`]:[]);
  const values=responses.map(r => r.status==='fulfilled'?r.value:null);
  state.runtime=values[0]?.daemon || null; state.config=values[1]?.configuration || null; state.revision=values[1]?.configuration_revision || null;
  state.providers=values[2]?.providers ?? null; state.models=values[3]?.models ?? null; state.agents=values[4]?.agents ?? null; state.integrations=values[5]?.integrations || [];
  state.loaded=true;
  $('connection').innerHTML=`<span class="dot ${state.runtime?'':'off'}"></span>${state.runtime?'本地已连接':'连接不可用'}`;
  $('load-error').hidden=!state.errors.length;
  $('load-error').innerHTML=state.errors.length?notice('部分信息读取失败，请刷新重试。'+detail(state.errors),'error'):'';
  $('updated').textContent='最近读取 '+new Date().toLocaleTimeString('zh-CN',{hour:'2-digit',minute:'2-digit'})+' · 不自动请求上游';
  $('refresh').disabled=false; $('content').setAttribute('aria-busy','false'); render();
}
function navigate(area) {
  if (!areas[area]) area='overview';
  state.area=area; state.query=''; clearReveal();
  if ($('dialog').open) $('dialog').close();
  const [title,eyebrow,description]=areas[area];
  $('breadcrumb').textContent=title; $('page-title').textContent=title; $('eyebrow').textContent=eyebrow; $('page-description').textContent=description;
  document.querySelectorAll('#navigation a').forEach(a => {if(a.dataset.area===area)a.setAttribute('aria-current','page');else a.removeAttribute('aria-current');});
  render();
}
function render() {
  if (!state.loaded) return;
  const actions={overview:button('添加接入','provider-add','','primary','plus'),providers:button('添加接入','provider-add','','primary','plus'),models:state.modelKind==='alias'?button('新建网关入口','gateway-entry-add','','primary','plus')+button('高级新建','alias-add','','','plus'):button('添加模型','model-add','','','plus'),agents:button('添加工具配置','agent-add','','primary','plus'),gateway:button('新建网关入口','gateway-entry-add','','primary','plus')+button('网关设置','gateway-configure','','','settings'),usage:''};
  $('page-actions').innerHTML=actions[state.area];
  if (!state.config) { $('content').innerHTML=empty('暂时无法读取配置','请检查本地配置或使用高级操作查看校验结果。',button('校验配置','operation','config validate'),'info'); return; }
  ({overview:renderOverview,providers:renderProviders,models:renderModels,agents:renderAgents,gateway:renderGateway,usage:renderUsage}[state.area])();
}
function metric(label, value, sub, glyph, status=false) {
  return `<div class="metric"><div class="metric-top">${label}${icon(glyph)}</div><div class="metric-value ${status?'status-value':''}">${escapeHtml(value)}</div><div class="metric-bottom">${escapeHtml(sub)}</div></div>`;
}
function authBadge(provider) {
  if (!provider.enabled) return badge('已停用');
  if (provider.authentication==='not_configured') return badge('待授权','amber');
  return badge('已配置授权','green');
}
function renderOverview() {
  const providers=state.providers, models=state.models, agents=state.agents;
  const running=state.runtime?.daemon?.inference?.state==='running';
  const ready=state.runtime?.gateway?.ready===true;
  // The derived gateway provider is inventory, not an editable access instance.
  const upstreamProviders=(providers || []).filter(p=>p.source!=='gateway');
  const needsAuth=upstreamProviders.filter(p=>p.enabled && p.authentication==='not_configured');
  const configuredProviders=Object.entries(state.config.providers);
  const upcoming=configuredProviders.filter(([,p])=>dateValue(p.subscription?.renewal_date)).sort((a,b)=>dateValue(a[1].subscription.renewal_date).localeCompare(dateValue(b[1].subscription.renewal_date)));
  const providerBody=providers===null?empty('接入暂不可用','请刷新后重试。'):upstreamProviders.length?upstreamProviders.slice(0,5).map(p=>`<div class="agent-row"><div class="avatar blue">${escapeHtml(serviceName(state.config.providers[p.id]).slice(0,1))}</div><div class="grow"><h3>${escapeHtml(providerName(p.id))}</h3><p>${escapeHtml(serviceName(state.config.providers[p.id]))} · ${Object.keys(state.config.providers[p.id]?.models || {}).length} 个模型</p></div>${authBadge(p)}${button('管理','provider-detail',p.id,'small')}</div>`).join(''):empty('还没有添加接入','添加 API 服务或受支持的订阅，再配置授权和模型。',button('添加接入','provider-add','','soft','plus'),'providers',true);
  const agentsBody=agentTypes.map(([id,name,mark,tone])=>{const targets=(agents || []).filter(t=>t.agent===id);return `<div class="agent-row"><div class="avatar ${tone}">${mark}</div><div class="grow"><h3>${name}</h3><p>${targets.length?`${targets.length} 个已保存配置 · 原生状态需检查`:'添加配置后选择模型'}</p></div>${button(targets.length?'管理':'设置',targets.length?'navigate':'agent-add',targets.length?'agents':id,'small')}</div>`;}).join('');
  const renewals=upcoming.length?upcoming.map(([id,p])=>{const date=dateValue(p.subscription.renewal_date);const today=new Date().toLocaleDateString('en-CA');return `<div class="list-row split"><div><h3>${escapeHtml(providerName(id))}</h3><small>${escapeHtml(p.subscription.plan || '手动记录的日期')} · 计费结果未知</small></div>${badge(date+(date<today?' · 日期已过':''),date<today?'amber':'')}</div>`;}).join(''):'<p class="muted">暂无已知续费日期。可在接入详情中记录计划和日期。</p>';
  const issues=needsAuth.length?notice(`${needsAuth.length} 个接入尚未配置授权。可以继续管理模型，使用前请完成授权。`,'warning'):'';
  $('content').innerHTML=`<div class="metrics">${metric('接入',providers===null?'—':upstreamProviders.length,'已添加的接入实例','providers')}${metric('模型',models?.filter(m=>m.kind==='concrete').length ?? '—',`${models?.filter(m=>m.kind==='alias').length ?? '—'} 个网关入口`,'models')}${metric('工具配置',agents?.length ?? '—','已保存的工具配置','agents')}${metric('网关',!state.runtime?'未知':running?(ready?'运行中':'运行中 · 待就绪'):'未启动',running?'仅转发已支持的原生协议':'可在网关页面启动','gateway',true)}</div>`+issues+`<div class="grid-two">${panel('接入','授权和模型按接入实例配置',providerBody,button('查看全部','navigate','providers','text small','arrow'))}${panel('编程工具','查看配置或添加工具配置',agentsBody)}</div><div class="steps"><button class="step" data-action="provider-add"><span class="step-number">01</span><span><strong>添加接入</strong><small>选择集成类型并配置授权</small></span></button><button class="step" data-action="navigate" data-id="models"><span class="step-number">02</span><span><strong>配置模型与网关入口</strong><small>登记模型，或让已有模型通过网关使用</small></span></button><button class="step" data-action="navigate" data-id="agents"><span class="step-number">03</span><span><strong>配置编程工具</strong><small>选择模型并应用到工具</small></span></button></div><div class="section-label"><h2>订阅与续费</h2><p>来自已保存的信息</p></div>${panel('已知续费日期','不推断扣款、剩余额度或续费结果',renewals)}`;
}
function searchBox(placeholder) { return `<div class="search">${icon('search')}<input id="search" type="search" aria-label="${placeholder}" placeholder="${placeholder}" value="${escapeHtml(state.query)}"></div>`; }
function renderProviders() {
  const count=state.providers===null?'—':state.providers.filter(p=>p.source!=='gateway').length;
  $('content').innerHTML=`<div class="toolbar">${searchBox('搜索接入名称或 ID')}<div class="toolbar-actions"><span class="muted">${count} 个接入</span>${button('刷新可查询额度','provider-quota-all','','small','refresh')}</div></div><div id="provider-list"></div>`;
  renderProviderList();
  $('search').addEventListener('input',e=>{state.query=e.target.value;renderProviderList();});
}
function renderProviderList() {
  if (!state.providers) { $('provider-list').innerHTML=empty('接入列表读取失败','点击右上角刷新重试。'); return; }
  const filtered=state.providers.filter(p=>p.source!=='gateway'&&`${p.id} ${providerName(p.id)} ${serviceName(state.config.providers[p.id])}`.toLowerCase().includes(state.query.toLowerCase()));
  if (!filtered.length) { $('provider-list').innerHTML=`<div class="panel">${empty(state.query?'没有匹配的接入':'还没有添加接入',state.query?'试试其他名称或 ID。':'选择集成类型或自定义端点，保存后配置授权和模型。',state.query?'':button('添加接入','provider-add','','primary','plus'),'providers')}</div>`; return; }
  const groups=Map.groupBy?Map.groupBy(filtered,p=>serviceName(state.config.providers[p.id])):filtered.reduce((m,p)=>{const k=serviceName(state.config.providers[p.id]);m.set(k,[...(m.get(k)||[]),p]);return m;},new Map());
  $('provider-list').innerHTML=[...groups].map(([name,providers])=>`<div class="section-label"><h2>${escapeHtml(name)}</h2><p>${providers.length} 个独立实例</p></div><div class="cards">${providers.map(p=>{const config=state.config.providers[p.id];const observation=p.observations?.observations?.find(o=>o.scope==='quota');return `<article class="provider-card"><div class="card-top"><div class="avatar blue">${escapeHtml(name.slice(0,1))}</div><div class="grow"><h3>${escapeHtml(providerName(p.id))}</h3><p class="mono">${escapeHtml(p.id)}</p></div>${authBadge(p)}</div><div class="card-facts">${fact('模型',Object.keys(config.models || {}).length+' 个')}${fact('订阅计划',config.subscription?.plan || '未记录')}${(quotaCard(observation) + quotaSuspensionCard(p))}${fact('使用此接入的工具',p.affected_targets+' 个配置')}</div><div class="card-actions">${button('管理接入','provider-detail',p.id,'small','',`管理接入 ${providerName(p.id)}`)}${button(p.authentication==='not_configured'?'配置授权':'更新授权','provider-auth',p.id,'soft small','key',`${p.authentication==='not_configured'?'配置授权':'更新授权'} ${providerName(p.id)}`)}</div></article>`;}).join('')}</div>`).join('');
}
function renderModels() {
  $('content').innerHTML=`<div class="toolbar"><div class="tabs" role="tablist" aria-label="模型类型"><button class="tab" role="tab" aria-selected="${state.modelKind==='concrete'}" data-action="model-tab" data-id="concrete">具体模型</button><button class="tab" role="tab" aria-selected="${state.modelKind==='alias'}" data-action="model-tab" data-id="alias">网关入口</button></div>${searchBox('搜索模型、入口或接入')}</div>${state.modelKind==='alias'?notice('网关入口是工具和客户端能选择的名字，引用一个或多个已有模型。它不复制模型，也不会自动修改工具配置；多来源优先级、回退和推理强度可以在管理入口中设置。'):notice('需要让编程工具通过网关选择某个模型时，点击模型旁的“通过网关使用”。原始模型编号仍可由直接调用网关的客户端使用。')}<div id="model-list"></div>`;
  renderModelList(); $('search').addEventListener('input',e=>{state.query=e.target.value;renderModelList();});
}
function renderModelList() {
  if (!state.models) {$('model-list').innerHTML=empty('模型列表读取失败','刷新后重试。');return;}
  const rows=state.models.filter(m=>m.kind===state.modelKind && m.id.toLowerCase().includes(state.query.toLowerCase()));
  if (!rows.length) {$('model-list').innerHTML=`<div class="panel">${empty(state.query?'没有匹配的模型':state.modelKind==='alias'?'还没有网关入口':'还没有登记模型',state.query?'试试其他关键词。':state.modelKind==='alias'?'给已有模型起一个工具能选择的名字。':'添加接入后，登记要使用的上游模型。',state.query?'':(state.modelKind==='alias'?button('新建网关入口','gateway-entry-add','','primary','plus'):button('添加模型','model-add','','primary','plus')))}</div>`;return;}
  $('model-list').innerHTML=`<div class="panel table-wrap"><table class="data-table"><thead><tr><th>模型 / 名称</th><th>${state.modelKind==='alias'?'来源模型':'接入'}</th><th>原生协议</th><th>状态</th><th>网关</th><th>操作</th></tr></thead><tbody>${rows.map(m=>{
    const config=m.kind==='concrete'?modelConfig(m.id):modelAlias(m.id);
    const protocols=m.kind==='alias'?(m.protocols || []):(m.published_protocols || []);
    const routes=m.kind==='concrete'?entriesForModel(m.id):[modelAlias(m.id)].filter(Boolean);
    const gatewayCell=routes.length
      ? `<div class="protocols">${routes.map(route=>badge(route.id,gatewayEntryState(route).tone)).join('')}</div><small class="label-note">${escapeHtml(gatewayEntryState(routes[0]).label)}</small>${m.kind==='concrete'?button('管理入口','gateway-entry-manage',m.id,'text small','settings'):''}`
      : m.kind==='concrete'?button('通过网关使用','gateway-entry-add',m.id,'small','plus'):badge('未创建','amber');
    return `<tr><td><strong>${escapeHtml(config?.overrides?.name || m.id)}</strong><small class="mono">${escapeHtml(m.id)}</small></td><td>${escapeHtml(m.kind==='alias'?`${config?.candidates?.length || 0} 个来源模型`:providerName(m.id.split('/')[0]))}</td><td><div class="protocols">${protocols.map(p=>badge(protocolNames[p] || p)).join('') || badge(m.kind==='alias'?'未声明':'未发布')}</div></td><td>${!m.enabled?badge('已停用'):m.availability==='authentication_missing'?badge('待授权','amber'):badge(m.kind==='alias'?'已配置':'待验证')}</td><td>${gatewayCell}</td><td><div class="actions">${m.kind==='alias'?button('管理','alias-edit',JSON.stringify([m.id]),'small'):button('管理','model-edit',m.id,'small')+button('详情','model-detail',m.id,'small soft')}</div></td></tr>`;
  }).join('')}</tbody></table></div>`;
}
function renderAgents() {
  $('content').innerHTML=notice('保存工具配置后，可先预览影响，再主动应用。保存不会自动改写工具文件。')+`<div class="cards">${agentTypes.map(([id,name,mark,tone])=>{const targets=(state.agents || []).filter(a=>a.agent===id);return `<section class="agent-card"><div class="card-top"><div class="avatar ${tone}">${mark}</div><div class="grow"><h3>${name}</h3><p>${targets.length} 个已保存配置</p></div>${badge(targets.length?'已登记':'未配置',targets.length?'green':'')}</div>${targets.length?targets.map(t=>`<div class="list-row"><strong>${escapeHtml(t.target)}</strong><small class="label-note mono">${escapeHtml(t.path)}</small><div class="detail-facts">${fact('默认模型',defaultLabel(state.config.agents[t.target]?.default,id))}${fact('原生应用状态','需要检查')}</div>${button('模型与应用','agent-detail',t.target,'small soft','arrow')}</div>`).join(''):'<p class="muted">添加此工具的本地配置，为它选择模型。</p>'}<div class="actions">${button('添加配置','agent-add',id,'small','plus')}</div></section>`;}).join('')}</div>`;
}
function clearReveal() { revealGeneration++;const output=$('revealed'); if(output){output.textContent='';output.hidden=true;} }
function gatewayEntryPanel() {
  const aliases=state.config?.model_aliases || [];
  const gateway=gatewayStatus();
  const body=aliases.length?`<div class="panel table-wrap"><table class="data-table"><thead><tr><th>网关入口</th><th>来源模型</th><th>协议</th><th>状态</th><th>操作</th></tr></thead><tbody>${aliases.map(alias=>{
    const status=gatewayEntryState(alias);
    const encoded=JSON.stringify([alias.id,(alias.candidates || [])[0] || '']);
    const blocked=alias.enabled===false || status.label==='来源不可用';
    const needsReload=status.label==='网关配置待重载';
    const next=blocked?'':!gateway.configured?button('配置网关','gateway-entry-setup',encoded,'small primary'):!gateway.known?button('检查网关','refresh-page','','small primary'):!gateway.running?button('启动网关','gateway-entry-setup',encoded,'small primary'):!gateway.ready||needsReload?button('检查网关','refresh-page','','small primary'):button('在工具中使用','navigate','agents','small primary');
    return `<tr><td><strong>${escapeHtml(alias.id)}</strong><small class="mono">工具里选择这个名字</small></td><td><div class="mono">${(alias.candidates || []).map(escapeHtml).join('<br>')}</div></td><td><div class="protocols">${(alias.protocols || []).map(protocol=>badge(protocolNames[protocol] || protocol)).join('') || badge('未声明')}</div></td><td>${badge(status.label,status.tone)}${status.detail?`<small class="label-note">${escapeHtml(status.detail)}</small>`:''}</td><td><div class="actions">${button('状态与下一步','gateway-entry-status',encoded,'small')}${next}${button('管理','alias-edit',JSON.stringify([alias.id]),'small soft')}</div></td></tr>`;
  }).join('')}</tbody></table></div>`:empty('还没有网关入口','网关可以先提供原始模型编号；编程工具只选择网关入口。给已有模型起一个名字，工具里就能选择它。',button('新建网关入口','gateway-entry-add','','primary','plus'),'models');
  return `<div class="section-label"><h2>工具可选的网关入口</h2><p>工具里显示的是入口名，不是原始模型编号</p></div>${panel('网关入口',aliases.length?`${aliases.length} 个入口；原始模型编号仍可由直接调用网关的客户端使用`:'还没有入口',body)}`;
}
function renderGateway() {
  const runtime=state.runtime; const gateway=state.config.gateway; const inference=runtime?.daemon?.inference;
  const running=inference?.state==='running'; const address=inference?.url || (gateway?.listen?'http://'+gateway.listen:null);
  const configured=!!gateway;
  $('content').innerHTML=`<div class="grid-two">${panel('网关','供支持相同协议的应用连接',`<div class="service-status"><div class="status-symbol">${icon('gateway')}</div><div><h3>${!runtime?'状态未知':running?'网关运行中':configured?'已配置 · 未启动':'尚未配置'}</h3><p>${running?(runtime.gateway?.ready?'服务报告已就绪':'服务尚未就绪，请检查配置与授权'):'需要通过网关使用模型时，再启动服务。'}</p></div></div>${address?`<div class="big-address"><code>${escapeHtml(address)}</code>${button('复制','copy',address,'small','copy')}</div>`:notice('先设置本地监听地址，保存后会生成共享密钥。')}${`<div class="actions">${button(configured?(running?'停止网关':'启动网关'):'配置网关',configured?'operation':'gateway-configure',configured?(running?'gateway stop':'gateway start'):'','primary',running?'gateway':'arrow')}${configured?button('修改设置','gateway-configure','','','settings'):''}</div>`}`)}${panel('连接与授权','共享密钥仅在主动查看时显示',`<div class="detail-facts">${fact('工具可选入口',(state.config?.model_aliases || []).length+' 个')}${fact('已启用模型',rawModelCount()+' 个')}${fact('进行中的请求',runtime?.active_requests ?? '未知')}${fact('登录时启动',runtime?.autostart?.login_enabled===true?'已注册':runtime?.autostart?.login_enabled===false?'未注册':'无法确认')}${fact('共享密钥状态',stateLabel(runtime?.shared_key?.loaded_state))}</div>${configured?`<div class="actions">${button('查看共享密钥','reveal','','','key')}${button('隐藏','hide-key','','small')}</div><div id="revealed" class="key-output mono" hidden></div>`:notice('配置网关后，可以在这里查看用于连接的共享密钥。')}`)}</div>${gatewayEntryPanel()}<div class="section-label"><h2>请求记录</h2>${button('读取记录','history','','small','history')}</div><div id="history-panel" class="panel">${empty('按需查看本地请求','仅记录经过此网关的请求，不包含直接连接流量，也不代表账户全部用量。',button('读取请求记录','history','','soft'),'history',true)}</div><div class="section-label"><h2>其他设置</h2></div><div class="actions">${button('登录时启动设置','autostart','','','settings')}${button('查看出站网络','operation','network show','','settings')}${button('网关高级操作','advanced','gateway','','settings')}</div>`;
  const supervision=runtime?.supervision;
  const supervisionNames={supervised:'已由系统托管',unsupervised:'当前进程未托管',starting:'正在启动',recovering:'正在自动恢复',stopped:'已停止',blocked:'需要处理',failed:'恢复失败',unavailable:'无法确认'};
  $('content').insertAdjacentHTML('beforeend',panel('系统托管','进程恢复、网关就绪和登录启动是独立状态',`<div class="detail-facts">${fact('托管状态',supervisionNames[supervision?.state] || '未知')}${fact('系统管理器',supervision?.manager || '未知')}${fact('退出登录后继续运行',supervision?.session?.survives_logout===true?'已确认支持':supervision?.session?.survives_logout===false?'当前会话不支持':'尚未确认')}${fact('最近阻塞原因',supervision?.reason_code || '无已报告阻塞')}</div>${running?`<div class="actions">${button('重启服务','operation','gateway restart','','refresh')}</div>`:''}${supervision?detail(supervision,'查看托管与恢复详情'):''}`));
}

// Usage analytics is a read-only projection over the local ledger. Every value
// keeps its typed state: an unknown counter, an unpriced axis, a missing
// percentile, an unknown group key, and an unavailable store are never
// rendered as zero. Reads are on demand; nothing polls and nothing mutates.
const usagePeriods=[['today','今天'],['7d','7 天'],['30d','30 天'],['90d','90 天'],['all','全部']];
const usageDimensions=[['provider','接入'],['model','模型'],['requested','请求模型'],['target','工具目标'],['protocol','原生协议'],['outcome','请求结果'],['origin','流量来源'],['day','本地日期']];
const usagePick=(table,value,fallback='未知')=>value==null?fallback:(table[value] || String(value));
const usagePeriodName=value=>(usagePeriods.find(([id])=>id===value) || [value,value])[1];
const usageDimensionName=value=>(usageDimensions.find(([id])=>id===value) || [value,value])[1];
const usageOutcomeNames={completed:'已完成',failed:'失败',rejected:'被拒绝',cancelled:'已取消',interrupted:'被中断',unknown:'结果未知'};
const usageRecordStates={reported:'已报告',partial:'部分观测',unknown:'未知',ambiguous:'歧义'};
const usageCoverageStates={available:'覆盖可用',absent:'尚无记录',unavailable:'覆盖不可用'};
const usageMembershipNames={admission:'准入时间',receipt:'接收时间',mixed:'混合'};
const usageBasisNames={consumed_percent:'已用百分比',remaining_percent:'剩余百分比',counters:'计数',credit:'Credit'};
const usageAccessNames={available:'可用',allowed:'允许访问',blocked:'已阻止',denied:'被拒绝',limited:'受限',unavailable:'不可用',unknown:'未知',expired:'已过期'};
const usageCostReasons={unpriced:'未定价',no_priced_axes:'无可用计价轴',mixed_billing_scope:'混合计费范围'};
const usageRuleNames={quota_pace:'额度节奏',unpriced_usage:'未计价用量',failure_cluster:'失败聚集',cost_concentration:'成本集中',latency_regression:'延迟回归',attribution_gap:'归属缺口'};
const usageRefusalNames={single_reading:'单次读数',binding_changed:'授权绑定已变更',window_before_coverage:'窗口早于覆盖范围',coverage_gap:'覆盖范围存在缺口',unknown_basis:'读数基准无法换算',low_usage:'用量过低',no_reset_clock:'没有合格的重置时间',mixed_credits:'混合 Credit 读数',below_threshold:'低于触发阈值',low_priced_share:'计价记录占比过低',low_samples:'样本不足',no_baseline:'没有对照周期'};
const usageReasonNames={store_absent:'本地账本尚未创建',store_unreadable:'账本无法读取',store_corrupt:'账本已损坏',store_version_unsupported:'账本版本不受支持',read_failed:'读取失败',usage_store_unavailable:'本地用量账本不可用',no_daemon_history:'守护进程未保留用量历史'};
const usageFailureNotes={invalid_arguments:'当前版本不接受这个用量读取参数。',unsupported_operation:'当前版本不提供此用量操作。',usage_store_unavailable:'本地用量账本不可用，不能推断用量。',internal:'本地服务内部错误。',not_found:'本地服务未提供此操作。'};
const usageScopeNote='覆盖范围仅限网关观测：tmax 网关之外的直连与原生上游流量未观测，显式探针单独计数，诊断请求历史不在本报告内。';
const usageNumber=value=>value==null?'未知':(Number.isSafeInteger(value)?value.toLocaleString('zh-CN'):String(value));
// Exact decimal strings are formatted as text; no float rounding is applied.
const usageMoney=estimate=>{const text=String(estimate ?? '');if(!/^-?\d+(\.\d+)?$/.test(text))return text || '未知';const negative=text.startsWith('-');const [whole,fraction='']=(negative?text.slice(1):text).split('.');return `${negative?'-':''}${whole}.${fraction.padEnd(6,'0').slice(0,6)}`;};
const usageInstant=value=>value==null?'未知':quotaTime(value);
const usageReasonText=code=>code==null?'未提供原因代码':`${usageReasonNames[code] || '请查看原因代码'}（${escapeHtml(String(code))}）`;
const usageFailureText=response=>{const body=response?.body || {};const code=String(body.code || '未知原因');const detail=body.blockers?.[0]?.message || body.message || '';const note=usageFailureNotes[code]?`（${usageFailureNotes[code]}）`:'';return `${detail?detail+' · ':''}${code}${note} · 退出码 ${response?.exit_code ?? '未知'}`;};
const usageActionText=action=>{
  if(!action || typeof action!=='object')return '未提供动作';
  if(action.operation){
    const args=Object.entries(action.arguments || {}).flatMap(([key,values])=>Array.isArray(values)?values.map(value=>`--${key} ${value}`):[]);
    return `建议执行：${[action.operation,...args].join(' ')}（需自行确认后执行，本页不提供执行按钮）`;
  }
  return String(action.message || '未提供动作');
};
const usageResetText=reset=>{if(reset==null)return '未返回重置时间';if(typeof reset==='string')return reset;return quotaReset(reset);};
const usageDayLabel=key=>/^\d{4}-\d{2}-\d{2}/.test(key)?key.slice(5):key;
async function usageFetch(operation,args) {
  const response=await execute(operation,[],args);
  if(!isSuccess(response))throw new Error(usageFailureText(response));
  return response.body.data;
}
function usageCoverageNotice(coverage,label) {
  const coverageState=coverage?.state;
  const tone=coverageState==='unavailable'?'error':coverageState==='absent'?'warning':'';
  const gaps=coverage?.gaps;
  const range=coverage?.oldest==null&&coverage?.newest==null?'无保留记录':`${usageInstant(coverage.oldest)} 至 ${usageInstant(coverage.newest)}`;
  const parts=[`保留范围 ${range}`,`保留记录 ${usageNumber(coverage?.retained_records)}`,`已逐出 ${usageNumber(coverage?.evicted)}`,`已丢弃 ${usageNumber(coverage?.dropped)}`,`已知缺口 ${usageNumber(Array.isArray(gaps)?gaps.length:gaps)}`];
  if(coverage?.cleared_at!=null)parts.push(`清空时间 ${usageInstant(coverage.cleared_at)}`);
  return notice(`<strong>${escapeHtml(label)}</strong>：${escapeHtml(usageCoverageStates[coverageState] || '状态未知')}${coverage?.reason_code!=null?` · ${usageReasonText(coverage.reason_code)}`:''}<p>${parts.map(escapeHtml).join(' · ')}</p>`,tone);
}
function usagePercentile(percentile,duration) {
  if(percentile==null) {
    if(duration?.state==='low_samples')return {value:'样本不足',sub:`${usageNumber(duration.samples)} 个样本，低于 ${usageNumber(duration.sample_minimum)} 个下限`};
    if(duration?.state==='no_records')return {value:'无样本',sub:'本周期没有带时长的完成请求'};
    return {value:'未知',sub:'未提供百分位或原因'};
  }
  return {value:`${usageNumber(percentile)} ms`,sub:`${usageNumber(duration?.samples)} 个样本 · 最近位法`};
}
function usageCostRow(cost) {
  const provider=cost?.provider;
  const estimate=cost?.estimate;
  const value=estimate==null?badge(usagePick(usageCostReasons,cost?.estimate_reason,'未提供估算'),'amber'):`<strong class="mono">USD ${escapeHtml(usageMoney(estimate))}</strong>`;
  const counts=`已计价 ${usageNumber(cost?.priced)} · 部分计价 ${usageNumber(cost?.partially_priced)} · 未计价 ${usageNumber(cost?.unpriced)}`;
  return `<tr><td><strong>${escapeHtml(provider==null?'未知':providerName(provider))}</strong><small class="mono">${escapeHtml(provider==null?'未知':provider)}</small></td><td>${value}${cost?.currency&&cost.currency!=='USD'?`<small class="label-note">币种 ${escapeHtml(String(cost.currency))}</small>`:''}</td><td>${escapeHtml(counts)}</td><td>${escapeHtml((cost?.sources || []).join('、') || '无')}</td><td>${escapeHtml((cost?.unpriceable_axes || []).join('、') || '无')}</td></tr>`;
}
function usageCostSection(data) {
  const costs=Array.isArray(data?.costs)?data.costs:[];
  const omitted=data?.omitted_costs;
  const note=notice('每个接入单独估算；不同接入、币种、窗口或单位的估算不相加，因此这里没有合计行。订阅用量按相同有效价格折算，是 API 等价估算，不是订阅费用或已发生扣款。');
  const body=costs.length?`<div class="panel table-wrap"><table class="data-table"><thead><tr><th>接入</th><th>成本估算</th><th>计价记录</th><th>价格来源</th><th>无法计价轴</th></tr></thead><tbody>${costs.map(usageCostRow).join('')}</tbody></table></div><p class="muted">${omitted?`另有 ${usageNumber(omitted)} 个接入超出上限未显示。`:'没有超出上限的接入。'}</p>`:empty('本周期没有接入成本','没有保留记录的接入不会出现在这里；未定价不等于零成本。','','providers',true);
  return `<div class="section-label"><h2>成本估算</h2><p>按接入实例，不合并</p></div>${note}${body}`;
}
function usageRowCost(row) {
  const cost=row?.cost;
  if(cost && typeof cost==='object') {
    if(cost.estimate==null)return badge(usagePick(usageCostReasons,cost.estimate_reason,'未定价'),'amber');
    return `<span class="mono">${escapeHtml(cost.currency || 'USD')} ${escapeHtml(usageMoney(cost.estimate))}</span>`;
  }
  return row?.cost_reason==='cross_provider'?badge('跨接入不合计',''):'未提供';
}
function usageBreakdownRow(row) {
  const tokens=row?.usage || {};
  const key=row?.key;
  return `<tr><td>${key==null?badge('未知','amber'):`<strong>${escapeHtml(String(key))}</strong>`}</td><td>${escapeHtml(usageNumber(row?.requests))}</td><td>${escapeHtml(usageNumber(tokens.input_tokens))}</td><td>${escapeHtml(usageNumber(tokens.output_tokens))}</td><td>${escapeHtml(usageNumber(tokens.cache_read_tokens))}</td><td>${escapeHtml(usageNumber(tokens.cache_write_tokens))}</td><td>${usageRowCost(row)}</td></tr>`;
}
function usageBreakdownSection(error) {
  const dimension=state.usageBreakdown;
  const data=state.usage?.breakdown;
  const rows=Array.isArray(data?.rows)?data.rows:[];
  const selector=`<select id="usage-breakdown-dimension" class="usage-select" aria-label="分组维度">${usageDimensions.map(([id,label])=>`<option value="${escapeHtml(id)}"${id===dimension?' selected':''}>${escapeHtml(label)}</option>`).join('')}</select>`;
  const heading=`<div class="section-label"><h2>分组统计</h2><div class="actions">${selector}${button('重新读取','usage-breakdown',dimension,'small','refresh')}</div></div>`;
  const body=error?notice('分组读取失败：'+escapeHtml(error)+'。','error')
    :!data?empty('尚未读取分组','选择维度后读取；只显示聚合行，不显示单条用量记录。','','models',true)
    :rows.length?`<div class="panel table-wrap"><table class="data-table"><thead><tr><th>${escapeHtml(usageDimensionName(dimension))}</th><th>请求数</th><th>输入</th><th>输出</th><th>缓存读</th><th>缓存写</th><th>成本估算</th></tr></thead><tbody>${rows.map(usageBreakdownRow).join('')}</tbody></table></div><p class="muted">${data.omitted_rows?`另有 ${usageNumber(data.omitted_rows)} 行超出上限未显示。`:'没有超出上限的分组行。'}</p>`
    :empty('本周期没有分组行','没有保留记录时不会有分组行；这不代表没有请求发生。','','models',true);
  return heading+body;
}
// Inline SVG geometry only: CSP `style-src 'self'` forbids style attributes and
// JS style mutation, so bar size comes from viewBox-scaled attributes.
function usageTrendChart(points) {
  const width=320,baseline=112,top=16,span=baseline-top,gap=3;
  const barWidth=Math.max(2,(width-8)/points.length-gap);
  const max=Math.max(...points.map(point=>point.value));
  const step=Math.max(1,Math.ceil(points.length/6));
  const bars=points.map((point,index)=>{
    const x=4+index*(barWidth+gap);
    const height=max>0&&point.value>0?Math.max(2,Math.round(point.value/max*span)):0;
    return `<rect class="usage-bar${max>0&&point.value===max?' is-peak':''}" x="${x.toFixed(2)}" y="${(baseline-height).toFixed(2)}" width="${barWidth.toFixed(2)}" height="${height.toFixed(2)}" rx="2"><title>${escapeHtml(point.key)} · ${escapeHtml(usageNumber(point.value))} 次请求</title></rect>`;
  }).join('');
  const labels=points.map((point,index)=>{
    if(index%step)return '';
    return `<text class="usage-chart-label" x="${(4+index*(barWidth+gap)+barWidth/2).toFixed(2)}" y="${baseline+15}">${escapeHtml(usageDayLabel(point.key))}</text>`;
  }).join('');
  const peakIndex=max>0?points.findIndex(point=>point.value===max):-1;
  const peak=peakIndex<0?'':`<text class="usage-chart-value" x="${(4+peakIndex*(barWidth+gap)+barWidth/2).toFixed(2)}" y="${(baseline-Math.max(2,Math.round(points[peakIndex].value/max*span))-5).toFixed(2)}">${escapeHtml(usageNumber(points[peakIndex].value))}</text>`;
  const flat=max>0?'':notice('所选周期内各日期的请求数都为 0，因此只显示基线；这不代表没有流量发生。','warning');
  return `<div class="usage-chart"><svg viewBox="0 0 ${width} 132" role="img" aria-label="每日请求数柱状图"><line class="usage-chart-axis" x1="2" y1="${baseline}" x2="${width-2}" y2="${baseline}"/>${bars}${labels}${peak}</svg></div>${flat}`;
}
function usageTrendSection(day,error) {
  const heading=`<div class="section-label"><h2>每日趋势</h2><p>按本地日期聚合</p></div>`;
  const note=notice('按日数据是聚合结果，不是用量记录；缺失或未知的日期不绘制，未知不等于零。');
  if(error)return heading+note+notice('按日趋势读取失败：'+escapeHtml(error)+'。','error');
  const rows=Array.isArray(day?.rows)?day.rows:[];
  const known=rows.filter(row=>row?.key!=null&&row.requests!=null&&Number.isFinite(Number(row.requests)));
  const unknownCount=rows.filter(row=>row?.key!=null&&(row.requests==null||!Number.isFinite(Number(row.requests)))).length;
  const unknownNote=unknownCount?notice(`${unknownCount} 个本地日期的请求数未知，未绘制；未知不等于零。`,'warning'):'';
  if(!known.length)return heading+note+unknownNote+empty('没有可绘制的按日数据','所选周期内没有按日聚合行；这不代表没有流量发生。','','models',true);
  const points=known.slice(-45).map(row=>({key:String(row.key),value:Math.max(0,Math.round(Number(row.requests)))}));
  const earlier=known.length-points.length;
  const omitted=day?.omitted_rows?`<p class="muted">另有 ${usageNumber(day.omitted_rows)} 行超出上限未显示。</p>`:'';
  const truncated=earlier?`<p class="muted">图表显示最近 ${points.length} 个日期，另有 ${earlier} 个更早的日期未绘制。</p>`:'';
  return heading+note+unknownNote+panel('每日请求数','不含探针的终结请求；柱高按区间最高值缩放',usageTrendChart(points))+truncated+omitted;
}
function usageReadingRow(reading) {
  const provider=reading?.provider;
  const percent=reading?.percent;
  const counters=reading?.counters;
  const value=percent!=null?`${escapeHtml(String(percent))}%`
    :counters!=null?`${escapeHtml(typeof counters==='object'?JSON.stringify(counters):String(counters))}${reading?.unit!=null?` ${escapeHtml(String(reading.unit))}`:''}`
    :'读数未知';
  return `<tr><td><strong>${escapeHtml(provider==null?'未知':providerName(provider))}</strong>${reading?.binding!=null?`<small class="mono">${escapeHtml(String(reading.binding))}</small>`:''}</td><td>${escapeHtml(reading?.window==null?'未知':String(reading.window))}</td><td>${escapeHtml(usagePick(usageBasisNames,reading?.basis))}</td><td>${value}</td><td>${escapeHtml(usageInstant(reading?.observed_at))}</td><td>${escapeHtml(reading?.source==null?'未知':String(reading.source))}</td><td>${escapeHtml(usagePick(usageAccessNames,reading?.access_state))}</td><td>${escapeHtml(usageResetText(reading?.reset))}</td></tr>`;
}
function usageReadingsSection(data) {
  const readings=Array.isArray(data?.allowances)?data.allowances:[];
  const omitted=data?.omitted_allowances;
  const note=notice('额度读数是有日期的展示证据，不是当前额度；不从已观测用量中扣减，也不计算剩余额度。当前额度观测仍是可用性、守卫与暂停判断的唯一权威来源。');
  const body=readings.length?`<div class="panel table-wrap"><table class="data-table"><thead><tr><th>接入</th><th>窗口</th><th>基准</th><th>读数</th><th>观测时间</th><th>来源</th><th>访问状态</th><th>重置</th></tr></thead><tbody>${readings.map(usageReadingRow).join('')}</tbody></table></div><p class="muted">${omitted?`另有 ${usageNumber(omitted)} 条读数超出上限未显示，保留的是最新读数。`:'没有超出上限的读数。'}</p>`:empty('本周期没有额度读数','发布额度观测时会保留一条带日期的读数；没有读数不代表额度未变动。','','providers',true);
  return `<div class="section-label"><h2>额度读数</h2><p>与已观测用量分开</p></div>${note}${body}`;
}
function usageEvidence(evidence) {
  if(evidence==null)return '';
  if(typeof evidence!=='object')return `<p class="usage-claim">${escapeHtml(String(evidence))}</p>`;
  const entries=Object.entries(evidence);
  const scalars=entries.filter(([,value])=>value==null||['string','number','boolean'].includes(typeof value));
  const nested=entries.filter(([,value])=>value!=null&&typeof value==='object');
  const facts=scalars.length?`<div class="detail-facts">${scalars.map(([key,value])=>fact(`证据 · ${key}`,value==null?'未知':String(value))).join('')}</div>`:'';
  return facts+(nested.length?detail(Object.fromEntries(nested),'查看证据中的结构化字段'):'');
}
function usageInsightCard(insight) {
  return `<article class="usage-insight"><div class="usage-insight-head"><h3>${escapeHtml(usagePick(usageRuleNames,insight?.rule,'未知规则'))}</h3>${badge('建议','amber')}</div><p class="usage-claim">${escapeHtml(insight?.claim==null?'未提供结论。':String(insight.claim))}</p>${usageEvidence(insight?.evidence)}<div class="detail-facts">${fact('依赖假设',insight?.assumption==null?'无':String(insight.assumption))}${fact('建议动作',usageActionText(insight?.action))}${fact('生成时间',usageInstant(insight?.generated_at))}</div>${detail(insight,'查看洞察原始字段')}</article>`;
}
function usageRefusalRow(refusal) {
  return `<div class="list-row split"><div class="grow"><strong>${escapeHtml(usagePick(usageRuleNames,refusal?.rule,'未知规则'))}</strong><small class="label-note">${escapeHtml(usagePick(usageRefusalNames,refusal?.reason,'未触发'))}${refusal?.reason!=null?` · ${escapeHtml(String(refusal.reason))}`:''}</small></div>${badge('未触发','')}</div>`;
}
function usageInsightsSection(insights,error) {
  const heading=`<div class="section-label"><h2>洞察与未触发规则</h2><div class="actions">${button('重新评估','usage-insights','','small','refresh')}</div></div>`;
  const banner=notice('洞察是确定性建议，只依据本报告证据；不会自动应用，不会创建告警，也不会修改路由、优先级、额度守卫或失败计数。');
  if(error)return heading+banner+notice('洞察读取失败：'+escapeHtml(error)+'。','error');
  const fired=Array.isArray(insights?.insights)?insights.insights:[];
  const refusals=Array.isArray(insights?.refusals)?insights.refusals:[];
  const omitted=insights?.omitted_insights,omittedRefusals=insights?.omitted_refusals;
  const cards=fired.length?`<div class="usage-insights">${fired.map(usageInsightCard).join('')}</div>`:empty('本周期没有触发的洞察','没有规则触发；这不代表用量健康，也不代表没有问题。',refusals.length?'':'','info',true);
  const refusalList=refusals.length?`<div class="panel"><div class="panel-header"><div><h2>未触发的规则</h2><p>每条给出第一个未满足的条件</p></div></div><div class="panel-body">${refusals.map(usageRefusalRow).join('')}</div></div>`:'';
  const notes=[omitted?`另有 ${usageNumber(omitted)} 条洞察超出上限未显示。`:'',omittedRefusals?`另有 ${usageNumber(omittedRefusals)} 条未触发记录超出上限未显示。`:''].filter(Boolean).map(escapeHtml).join(' ');
  return heading+banner+cards+refusalList+(notes?`<p class="muted">${notes}</p>`:'')+(!fired.length&&!refusals.length?notice('本次评估没有适用的规则范围。','warning'):'');
}
function usageReport(summary,day,insights,notes) {
  const coverage=summary?.coverage;
  const scope=notice(usageScopeNote);
  const banner=usageCoverageNotice(coverage,'账本覆盖');
  const readingsBanner=coverage?.readings?usageCoverageNotice(coverage.readings,'额度读数覆盖'):'';
  if(coverage?.state!=='available') {
    const absent=coverage?.state==='absent';
    const reason=absent
      ?'账本尚未记录任何用量，因此没有可显示的请求、成本或读数；未触发的规则仍会说明原因。这不代表没有流量发生。'
      :'覆盖范围当前不可用，因此不显示请求、成本、读数或洞察；未知与不可用都不等于零。';
    const head=banner+readingsBanner+scope+notice(reason,absent?'warning':'error');
    // An absent store still evaluates every period-wide rule, and each refusal
    // is that rule's first failing condition, so refusals render with their
    // rule and reason labels. Unavailable coverage fabricates no insight or
    // refusal, so only a failed read adds its typed notice there.
    if(absent)return head+`<div id="usage-insights">${usageInsightsSection(insights,notes?.insights)}</div>`;
    return head+(notes?.insights?`<div id="usage-insights">${usageInsightsSection(null,notes.insights)}</div>`:'');
  }
  const totals=summary.totals || {};
  const tokens=totals.usage || {};
  const recordStates=totals.usage_states || {};
  const outcomes=totals.outcomes || {};
  const duration=totals.duration || {};
  const p50=usagePercentile(duration.p50_ms,duration),p90=usagePercentile(duration.p90_ms,duration);
  const metrics=`<div class="metrics">${metric('请求数',usageNumber(totals.requests),'不含探针的终结请求','models')}${metric('探针请求',usageNumber(totals.probes),'单独计数，不计入客户端流量','search')}${metric('时长 p50',p50.value,p50.sub,'history',true)}${metric('时长 p90',p90.value,p90.sub,'history',true)}${metric('输入 token',usageNumber(tokens.input_tokens),'互斥桶 · 未知不等于 0','arrow')}${metric('输出 token',usageNumber(tokens.output_tokens),'互斥桶 · 未知不等于 0','arrow')}${metric('缓存读取 token',usageNumber(tokens.cache_read_tokens),'不计入输入或输出','arrow')}${metric('缓存写入 token',usageNumber(tokens.cache_write_tokens),'不计入输入或输出','arrow')}</div>`;
  const tokenPanel=panel('Token 计数','四个互斥桶分别求和；缓存读取与写入不计入输入或输出',`<div class="detail-facts">${fact('输入 token',usageNumber(tokens.input_tokens))}${fact('输出 token',usageNumber(tokens.output_tokens))}${fact('缓存读取 token',usageNumber(tokens.cache_read_tokens))}${fact('缓存写入 token',usageNumber(tokens.cache_write_tokens))}</div><div class="detail-facts">${Object.entries(usageRecordStates).map(([key,label])=>fact(`记录状态 · ${label}`,usageNumber(recordStates[key]))).join('')}</div>${notice('token 数为供应商报告值，不能跨供应商直接比较；未知、部分与歧义的记录不计入受影响的轴，已知零是有效值。')}`);
  const outcomePanel=panel('请求结果','按最终结果各计一次；进行中的请求不记录',`<div class="detail-facts">${Object.entries(usageOutcomeNames).map(([key,label])=>fact(label,usageNumber(outcomes[key]))).join('')}</div>${notice('结果计数是网关观测值，不代表上游是否计费。')}`);
  const period=`<div class="detail-facts">${fact('周期',`${usagePeriodName(summary.period?.kind)} · ${usageInstant(summary.period?.since)} 至 ${usageInstant(summary.period?.until)}`)}${fact('时区',summary.period?.timezone || '未知')}${fact('周期归属时间基准',usagePick(usageMembershipNames,totals.membership_basis))}</div>`;
  return banner+readingsBanner+scope+period+metrics+`<div class="grid-two">${tokenPanel}${outcomePanel}</div>`+usageCostSection(summary)+`<div id="usage-breakdown">${usageBreakdownSection(notes?.breakdown)}</div>`+`<div id="usage-trend">${usageTrendSection(day,notes?.day)}</div>`+usageReadingsSection(summary)+`<div id="usage-insights">${usageInsightsSection(insights,notes?.insights)}</div>`+detail(summary,'查看报告原始字段');
}
function usageEmptyState() {
  return empty('按需查看用量报告','读取本地账本中经过网关的用量、每接入成本估算、按日趋势、额度读数与证据约束的洞察。只读取本地数据，不请求上游，也不会自动刷新。',button('读取用量报告','usage-read','','soft'),'usage',true);
}
function usagePanelBody() {
  const cached=state.usage;
  const error=state.usageError!=null?notice('读取失败：'+escapeHtml(state.usageError)+'。'+(cached?'已保留上一次成功读取的内容；':'')+'失败与未知都不等于零。','error'):'';
  return error+(cached?.summary?usageReport(cached.summary,cached.day,cached.insights,cached.notes || {}):usageEmptyState());
}
function usageBindBreakdown() {
  const select=$('usage-breakdown-dimension');
  select?.addEventListener('change',()=>{dispatch('usage-breakdown',select.value).catch(error=>toast(error.message));});
}
function renderUsage() {
  const tabs=usagePeriods.map(([id,label])=>`<button class="tab" role="tab" aria-selected="${state.usagePeriod===id}" data-action="usage-period" data-id="${id}">${escapeHtml(label)}</button>`).join('');
  $('content').innerHTML=`<div class="toolbar"><div class="tabs" role="tablist" aria-label="统计周期">${tabs}</div><div class="toolbar-actions">${button('重新读取','usage-read','','small','refresh')}</div></div><div id="usage-panel">${usagePanelBody()}</div>`;
  usageBindBreakdown();
}
async function usageRead() {
  const container=$('usage-panel');if(!container)return;
  const generation=state.generation,request=++state.usageRequest,period=state.usagePeriod;
  // A full read re-renders every widget, so widget reads still in flight are obsolete.
  state.usageBreakdownRequest++;state.usageInsightsRequest++;
  container.innerHTML='<div class="loading">正在读取用量报告…</div>';
  let summary=null;
  try { summary=await usageFetch('usage summary',{period:[period]}); }
  catch(error) {
    if(state.area!=='usage'||generation!==state.generation||request!==state.usageRequest||container!==$('usage-panel'))return;
    state.usageError=error.message;
    container.innerHTML=usagePanelBody();
    return;
  }
  const notes={};
  const [breakdown,day,insights]=await Promise.all([
    usageFetch('usage breakdown',{period:[period],by:[state.usageBreakdown]}).catch(error=>{notes.breakdown=error.message;return null;}),
    usageFetch('usage breakdown',{period:[period],by:['day']}).catch(error=>{notes.day=error.message;return null;}),
    usageFetch('usage insights',{period:[period]}).catch(error=>{notes.insights=error.message;return null;}),
  ]);
  if(state.area!=='usage'||generation!==state.generation||request!==state.usageRequest||container!==$('usage-panel'))return;
  state.usage={summary,breakdown,day,insights,notes};
  state.usageError=null;
  container.innerHTML=usagePanelBody();
}
// Each usage read owns one generation: the summary read, the breakdown read, and
// the insights read cancel only their own in-flight response. A shared counter
// let one widget's read drop another widget's response and leave that widget's
// loading panel on screen forever.
function usageInvalidateReads() {
  state.usageRequest++;state.usageBreakdownRequest++;state.usageInsightsRequest++;
}
async function usageBreakdownRead(dimension) {
  if(!usageDimensions.some(([id])=>id===dimension)){toast('未知的分组维度。');return;}
  state.usageBreakdown=dimension;
  const container=$('usage-breakdown');
  if(!container||!state.usage){renderUsage();return;}
  const request=++state.usageBreakdownRequest;
  container.innerHTML='<div class="loading">正在读取分组…</div>';
  try {
    const data=await usageFetch('usage breakdown',{period:[state.usagePeriod],by:[dimension]});
    if(request!==state.usageBreakdownRequest)return;
    state.usage.breakdown=data;state.usage.notes.breakdown=null;
  } catch(error) {
    if(request!==state.usageBreakdownRequest)return;
    state.usage.notes.breakdown=error.message;
  }
  if(request!==state.usageBreakdownRequest||$('usage-breakdown')!==container)return;
  container.innerHTML=usageBreakdownSection(state.usage.notes.breakdown);
  usageBindBreakdown();
}
async function usageInsightsRead() {
  const container=$('usage-insights');
  if(!container||!state.usage){renderUsage();return;}
  const request=++state.usageInsightsRequest;
  container.innerHTML='<div class="loading">正在重新评估洞察…</div>';
  try {
    const data=await usageFetch('usage insights',{period:[state.usagePeriod]});
    if(request!==state.usageInsightsRequest)return;
    state.usage.insights=data;state.usage.notes.insights=null;
  } catch(error) {
    if(request!==state.usageInsightsRequest)return;
    state.usage.notes.insights=error.message;
  }
  if(request!==state.usageInsightsRequest||$('usage-insights')!==container)return;
  container.innerHTML=usageInsightsSection(state.usage.insights,state.usage.notes.insights);
}

function openDialog(title, body, eyebrow='WORKSPACE') {
  stopLoginPolling();
  state.dialogGeneration++;
  $('dialog-title').textContent=title; $('dialog-eyebrow').textContent=eyebrow; $('dialog-content').innerHTML=body;
  if (!$('dialog').open) $('dialog').showModal();
  $('dialog-content').querySelector('input:not([type=hidden]),select,button')?.focus();
  return state.dialogGeneration;
}
function field(name, label, value='', options={}) {
  const attributes=`id="f-${escapeHtml(name)}" name="${escapeHtml(name)}" ${options.required?'required':''} ${options.readonly?'readonly':''} autocomplete="off"`;
  let control;
  if (options.options) control=`<select ${attributes}>${options.options.map(o=>{const [v,t]=Array.isArray(o)?o:[o,o];return `<option value="${escapeHtml(v)}" ${String(value)===String(v)?'selected':''}>${escapeHtml(t)}</option>`;}).join('')}</select>`;
  else if(options.multiline) control=`<textarea ${attributes} placeholder="${escapeHtml(options.placeholder || '')}">${escapeHtml(value)}</textarea>`;
  else control=`<input ${attributes} type="${options.type || 'text'}" value="${escapeHtml(value)}" placeholder="${escapeHtml(options.placeholder || '')}">`;
  return `<label class="field"><span>${escapeHtml(label)}${options.required?' <span class="required">*</span>':''}</span>${control}${options.help?`<small>${escapeHtml(options.help)}</small>`:''}</label>`;
}
const value = name => $('f-'+name)?.value ?? '';
function failureConditionFields(prefix, conditions) {
  return field(prefix+'-statuses','HTTP 错误状态码',(conditions?.http_statuses || (conditions ? [] : [429])).join(', '),{help:'逗号分隔的 400–599 整数，例如 429, 503。留空表示不匹配 HTTP 状态码。'})+
    '<div class="form-grid">'+field(prefix+'-connection','连接建立失败',String(conditions?.connection_errors ?? !conditions),{options:[['false','不匹配'],['true','匹配']]})+
    field(prefix+'-transport','传输中断 / 响应读取失败',String(conditions?.transport_errors ?? false),{options:[['false','不匹配'],['true','匹配']]})+
    field(prefix+'-quota','接入方确认的配额拒绝',String(conditions?.quota_denials ?? false),{options:[['false','不匹配'],['true','匹配']],help:'只匹配接入方以结构化证据确认的配额拒绝，不按普通 HTTP 状态码推断。'})+'</div>';
}
function failureConditionArguments(prefix, path, clears) {
  const text=value(prefix+'-statuses').trim();const statuses=text?text.split(',').map(status=>status.trim()):[];
  if(statuses.some(status=>!/^\d{3}$/.test(status)||Number(status)<400||Number(status)>599))throw Error('HTTP 状态码必须是逗号分隔的 400–599 整数。');
  if(new Set(statuses).size!==statuses.length)throw Error('HTTP 状态码不能重复。');
  const connection=value(prefix+'-connection')==='true',transport=value(prefix+'-transport')==='true',quota=value(prefix+'-quota')==='true';
  if(!statuses.length&&!connection&&!transport&&!quota)throw Error('请至少选择一种错误条件。');
  if(!statuses.length)clears.push(path+'.http_statuses');
  return [...(statuses.length?[path+'.http_statuses',statuses.join(',')]:[]),path+'.connection_errors',String(connection),path+'.transport_errors',String(transport),path+'.quota_denials',String(quota)];
}
function bindPolicyFields(mode, container) {
  const update=()=>{const enabled=value(mode)==='configured';$(container).hidden=!enabled;$(container).querySelectorAll('input,select,textarea').forEach(input=>input.disabled=!enabled);};
  $('f-'+mode).addEventListener('change',update);update();
}
const failureAmbiguityWarning = '传输中断和部分 HTTP 错误（尤其 5xx）不能证明上游未执行请求；重发可能造成重复推理、计费或其他副作用。请仅选择可以接受此风险的错误条件。';
function signedInteger(text, label) {
  if(!/^[+-]?\d+$/.test(text))throw Error(label+'必须是整数。');
  const integer=BigInt(text);if(integer < -9223372036854775808n || integer > 9223372036854775807n)throw Error(label+'超出 64 位整数范围。');
  return integer.toString();
}
function hoursToSeconds(text) {
  const match=/^(\d+)(?:\.(\d+))?$/.exec(text);if(!match)throw Error('持续小时数必须是正十进制数。');
  const scale=10n**BigInt((match[2] || '').length),seconds=BigInt(match[1]+(match[2] || ''))*3600n;
  if(seconds===0n||seconds%scale!==0n)throw Error('持续小时数必须大于零，并精确对应整数秒（例如 0.5 小时为 1800 秒）。');
  const result=seconds/scale;if(result>9223372036854775807n/1000n)throw Error('持续时长超出支持范围，最多为 9223372036854775 秒。');
  return result.toString();
}
const preciseInteger = number => Number.isSafeInteger(number)?String(number):'超出浏览器精确整数显示范围';
function resultMessage(response) {
  const body=response.body;
  const known={unsupported_protected_input:'当前 Windows 版本无法接收受保护输入。配置尚未完成，需要修复运行时后再试。',inputs_changed:'配置已被其他操作更新。请关闭此表单，刷新页面后重新编辑。',target_incomplete:'请先添加模型来源和模型；Codex 还需选择默认模型。',native_schema_incompatible:'当前安装的是 OpenCode 1，请升级到 OpenCode 2 后应用配置。',credential_unavailable:'授权凭据不可用，请检查接入授权配置。',saved_not_active:'配置已保存，但未生效。请检查原因后重新加载配置。',awaiting_native_reload:'配置已写入，请重启或重新加载对应编程工具。',unresolved_reference:'还有其他配置引用此项。请先调整相关模型、别名或工具配置。',active_requests:'仍有请求进行中。请等待请求结束后再停止。',restart_required:'配置需要重启网关才能生效。',login_source_required:'请选择负责登录的工具配置。',interactive_required:'此操作需要交互登录，请通过本地命令行完成登录后刷新状态。'};
  return known[body.code] || body.blockers?.[0]?.message || (isSuccess(response)?(body.status==='dry_run'?'预览完成，没有执行修改。':'操作已完成。'):'操作未完成，请查看原因。');
}
const warningText=w=>({listener_restart_required:'配置已保存，需要主动重启网关后生效。',saved_not_active:'配置已保存，运行时尚未生效；请检查并重新加载，不要重复创建。'}[w.code] || (typeof w==='string'?w:w.message || w.code));
function presentResult(response, container) {
  const body=response.body; const success=isSuccess(response); const warnings=[...(body.warnings || []),...(body.data?.warnings || [])];
  const next=body.next_actions || body.data?.next_actions || [];
  const hasWarning=warnings.length>0 || ['failed','blocked','unavailable'].includes(body.data?.activation?.activation || body.data?.activation?.state);
  const changes=body.changes || body.data?.changes || [];
  const preview=body.status==='dry_run'&&changes.length?`<p>涉及 ${changes.length} 项变更：</p><ul>${changes.slice(0,8).map(c=>`<li>${escapeHtml(({add:'新增',remove:'移除',replace:'更新'}[c.kind] || '更改')+' · '+(c.path || c.resource?.id || '当前配置'))}</li>`).join('')}</ul>${changes.length>8?'<p>其余变更见完整详情。</p>':''}`:'';
  container.innerHTML=`<div class="result-box ${!success?'error':''}" role="status"><h3>${body.status==='dry_run'?'变更预览':success?(hasWarning?'已完成，请留意提示':'操作完成'):(body.status==='incomplete'?'部分完成，需要后续操作':'操作未完成')}</h3><p>${escapeHtml(resultMessage(response))}</p>${body.data?.save==='saved'?'<p>设置已保存。原生工具文件是否应用，请以应用结果为准。</p>':''}${preview}${warnings.length?`<ul>${warnings.map(w=>`<li>${escapeHtml(warningText(w))}</li>`).join('')}</ul>`:''}${next.length?`<ul>${next.map(a=>`<li>${escapeHtml(typeof a==='string'?a:a.message || a.operation || a.command || JSON.stringify(a))}</li>`).join('')}</ul>`:''}${detail(response)}</div>`;
}
function formDialog(title, description, fields, build, options={}) {
  const revision=state.revision;
  const generation=openDialog(title,`<p class="form-intro">${description}</p><form id="action-form">${fields}<div class="form-actions">${button('取消','close')}${options.preview===false?'':'<button class="btn" type="submit" name="intent" value="preview" formnovalidate>预览影响</button>'}<button class="btn primary" type="submit" name="intent" value="save">${options.submit || '保存'}</button></div><div id="form-result" aria-live="polite"></div></form>`,options.eyebrow || 'CONFIGURATION');
  $('action-form').addEventListener('submit',async event=>{
    event.preventDefault(); if(state.busy)return;
    const preview=event.submitter?.value==='preview'; let request;
    if(preview && [...$('action-form').elements].some(input=>input.type!=='password' && input.reportValidity && !input.reportValidity()))return;
    try {request=build();}catch(error){$('form-result').innerHTML=notice(escapeHtml(error.message),'error');return;}
    const optionsForRequest={...request.options,preview,revision:Object.hasOwn(request.options || {},'revision')?request.options.revision:revision};
    // Remove protected values before awaiting any request; previews never send them.
    document.querySelectorAll('#dialog input[type=password]').forEach(input=>{input.value='';});
    if(preview){optionsForRequest.key=null;}
    state.busy=true; $('action-form').querySelectorAll('button').forEach(b=>b.disabled=true);
    try {
      const response=await execute(request.operation,request.operands || [],request.args || {},optionsForRequest);
      if(generation!==state.dialogGeneration)return;
      presentResult(response,$('form-result'));
      if(!preview) await refresh();
      if(generation!==state.dialogGeneration)return;
      const needsAttention=response.body.warnings?.length || response.body.data?.warnings?.length || ['failed','blocked','unavailable'].includes(response.body.data?.activation?.activation || response.body.data?.activation?.state);
      if(isSuccess(response)&&!preview&&!needsAttention){
        if(options.onSaved)await options.onSaved(request,response);
        if(!options.stayOpen){toast(options.success || '设置已保存');if(!options.onSaved)$('dialog').close();}
      }
      if(isSuccess(response)&&!preview && generation===state.dialogGeneration && $('action-form')){$('action-form').dataset.saved='true';}
    } catch(error) {if(generation===state.dialogGeneration)$('form-result').innerHTML=notice(escapeHtml(error.message),'error');}
    finally {request=null;optionsForRequest.key=null;state.busy=false;if(generation===state.dialogGeneration)$('action-form')?.querySelectorAll('button').forEach(b=>{b.disabled=b.value==='save' && $('action-form').dataset.saved==='true';});}
  });
  return generation;
}

function suggestedId(base) {
  const ids=state.config?.providers || {}; if(!Object.hasOwn(ids,base))return base;
  let n=2;while(Object.hasOwn(ids,`${base}-${n}`))n++;return `${base}-${n}`;
}
async function addProvider() {
  const generation=formDialog('添加接入','选择目录提供商，或手动填写接入配置。先保存接入，再单独配置授权。',
    field('setup','配置方式','custom',{options:[['catalog','从 models.dev 目录选择'],['custom','手动选择集成类型 / 自定义端点']]})+
    '<div id="catalog-fields" hidden><div id="catalog-selector"></div></div>'+
    field('integration','集成类型',state.integrations.find(i=>i.id==='deepseek')?'deepseek':'custom',{options:state.integrations.map(i=>[i.id,integrationNames[i.id] || i.id]),required:true})+
    '<div id="endpoint-fields"></div><div class="form-grid">'+field('id','本地 ID',suggestedId('deepseek'),{required:true,help:'用于模型引用，可使用自己的名称。'})+field('name','显示名称','',{placeholder:'例如：我的 DeepSeek'})+'</div>',()=>{
      const args={set:['integration',value('integration')]};
      if(value('setup')==='catalog'){if(!value('metadata'))throw Error('请先选择目录提供商。');args.set.push('metadata',value('metadata'));}
      if(value('name'))args.set.push('overrides.name',value('name'));
      const endpoints=[];document.querySelectorAll('[data-endpoint]').forEach(input=>{if(input.value.trim())endpoints.push(input.dataset.endpoint,input.value.trim());});
      if(endpoints.length)args.endpoint=endpoints;
      return {operation:'provider add',operands:[value('id').trim()],args};
    },{success:'接入已添加。接下来可以配置授权和模型。'});
  let idEdited=false; $('f-id').addEventListener('input',()=>{idEdited=true;});
  const updateIntegration=()=>{
    const integration=state.integrations.find(i=>i.id===value('integration'));
    if(!idEdited)$('f-id').value=suggestedId(value('setup')==='catalog'&&value('metadata')?value('metadata'):value('integration'));
    const support=integration?.endpoint_support;
    if(support?.kind==='custom')$('endpoint-fields').innerHTML=notice('为需要使用的协议填写对应基础地址，至少填写一个。')+(integration.protocols || []).map(p=>field('endpoint-'+p,protocolNames[p]+' 基础地址','',{type:'url',placeholder:'https://api.example.com/v1'})).join('');
    else $('endpoint-fields').innerHTML=notice('基础地址与原生协议使用所选集成类型的内置配置。'+(support?.endpoints?'<br>'+Object.entries(support.endpoints).map(([p,url])=>`${escapeHtml(protocolNames[p])} · <span class="mono">${escapeHtml(url)}</span>`).join('<br>'):''));
    document.querySelectorAll('[id^="f-endpoint-"]').forEach(input=>input.dataset.endpoint=input.id.slice('f-endpoint-'.length));
  };
  $('f-integration').addEventListener('change',updateIntegration);updateIntegration();
  let catalogLoaded=false;
  $('f-setup').addEventListener('change',async()=>{
    const selected=value('setup')==='catalog';$('catalog-fields').hidden=!selected;
    if(!selected || catalogLoaded)return;
    $('catalog-selector').innerHTML='<p class="form-intro">正在读取本地目录…</p>';
    try {const data=await read('catalog providers');if(generation!==state.dialogGeneration)return;const providers=data.providers || [];
      $('catalog-selector').innerHTML=providers.length?field('metadata','目录提供商','',{options:[['','请选择'],...providers.map(p=>[p.id,p.name || p.id])],help:'只读取本地目录，不自动下载或更新。'}):notice('本地目录暂无条目。可使用手动配置，或在高级操作中刷新并接受目录。','warning');
      $('f-metadata')?.addEventListener('change',()=>{
        const selected=providers.find(p=>p.id===value('metadata'));
        const integration=selected?.integration_choices?.[0]?.integration;
        if(integration && state.integrations.some(i=>i.id===integration))$('f-integration').value=integration;
        updateIntegration();
      });catalogLoaded=true;
    }catch(error){if(generation===state.dialogGeneration)$('catalog-selector').innerHTML=notice(escapeHtml(error.message)+'。可以改用手动配置。','warning');}
  });
}

function editProvider(id) {
  const p=state.config.providers[id];if(!p)return;
  formDialog('编辑接入',`编辑 ${escapeHtml(id)} 的显示和订阅信息。留空会恢复名称继承或清除对应的手动订阅信息。`,
    field('name','显示名称',p.overrides?.name || '',{help:'不改变本地 ID 或模型引用。'})+
    '<div class="form-grid">'+field('plan','订阅计划',p.subscription?.plan || '')+field('renewal','续费日期',dateValue(p.subscription?.renewal_date) || '',{type:'date'})+'</div>'+field('enabled','接入状态',String(p.enabled),{options:[['true','启用'],['false','停用']]}),()=>{
      const args={set:['enabled',value('enabled')],clear:[]};
      for(const [fieldName,v] of [['overrides.name',value('name')],['subscription.plan',value('plan')],['subscription.renewal_date',value('renewal')]]){
        if(v)args.set.push(fieldName,v);else args.clear.push(fieldName);
      }
      return {operation:'provider update',operands:[id],args};
    });
}
function providerFailurePolicy(id) {
  const policy=state.config.providers[id]?.failure_policy;
  const duration=Number.isSafeInteger(policy?.duration_seconds)?String(policy.duration_seconds/3600):policy?'':'1';
  formDialog('错误优先级策略',`配置 ${escapeHtml(id)} 连续命中错误后的固定优先级。表单建议值不会自动应用；新策略默认停用，必须明确选择启用。`,
    field('policy-mode','策略配置',policy?'configured':'absent',{options:[['absent','不配置 / 清除策略'],['configured','配置策略']]})+
    '<div id="failure-policy-fields">'+field('policy-enabled','策略开关',String(policy?.enabled ?? false),{options:[['false','停用'],['true','明确启用策略']]})+
    failureConditionFields('policy',policy?.errors)+'<div class="form-grid">'+field('policy-threshold','连续错误次数',policy?.consecutive_failures ?? 3,{help:'必须为 1–4294967295 的整数；成功请求会清除普通连续计数。'})+
    field('policy-priority','触发后的固定优先级',Number.isSafeInteger(policy?.priority)?String(policy.priority):policy?'':'-100',{help:'64 位有符号整数，可为负数；替换候选的最终优先级，不是上限或扣分。大整数请手动输入准确值。'})+'</div>'+
    field('policy-hours','持续小时数',duration,{help:policy&&Number.isSafeInteger(policy.duration_seconds)?`当前精确时长：${policy.duration_seconds} 秒。保留此显示值将保留原始秒数；修改后须能精确换算为整数秒。`:'正十进制数，必须精确换算为整数秒，例如 1 或 0.5。'})+
    notice('触发后采用固定到期时间；期间成功或继续失败都不会提前结束或延长。到期后重新计数，也可在详情中主动重置。')+notice(failureAmbiguityWarning,'warning')+'</div>',()=>{
      const args={set:[],clear:[]};
      if(value('policy-mode')==='absent'){if(policy)args.clear.push('failure_policy');else throw Error('当前未配置策略；请选择配置策略后保存。');}
      else {
        const threshold=value('policy-threshold').trim();if(!/^\d+$/.test(threshold)||BigInt(threshold)<1n||BigInt(threshold)>4294967295n)throw Error('连续错误次数必须是 1–4294967295 的整数。');
        const seconds=policy&&Number.isSafeInteger(policy.duration_seconds)&&value('policy-hours').trim()===duration?String(policy.duration_seconds):hoursToSeconds(value('policy-hours').trim());
        args.set=['failure_policy.enabled',value('policy-enabled'),...failureConditionArguments('policy','failure_policy.errors',args.clear),'failure_policy.consecutive_failures',BigInt(threshold).toString(),'failure_policy.priority',signedInteger(value('policy-priority').trim(),'固定优先级'),'failure_policy.duration_seconds',seconds];
      }
      if(!args.set.length)delete args.set;
      if(!args.clear.length)delete args.clear;
      return {operation:'provider update',operands:[id],args};
    });
  bindPolicyFields('policy-mode','failure-policy-fields');
}
function providerFailureState(data, id) {
  const selected=data.failure_state,loaded=selected?.views?.loaded,saved=selected?.views?.file || selected;
  const labels={not_configured:'未配置策略',disabled:'策略已停用',unavailable:'状态不可用',idle:'尚未累计错误',tracking:'正在累计连续错误',active:'固定优先级生效中',expired:'固定优先级已到期'};
  const renderView=(failure,title,projection)=>{
    const heading=`<h3 class="subheading">${escapeHtml(title)}</h3>`;
    if(!failure||!Object.hasOwn(labels,failure.state))return heading+notice('检查结果未提供可识别的错误策略状态，无法判断连续错误次数或固定优先级。请刷新重试。','warning');
    const trigger=failure.trigger_reason;
    const triggerText=trigger?[trigger.status?`HTTP ${trigger.status}`:'',({upstream_connection_failed:'连接建立失败',upstream_transport_failed:'传输中断',quota_suspended:'配额拒绝'}[trigger.reason_code] || trigger.reason_code || '')].filter(Boolean).join(' · ') || '未知':'无';
    const unavailable=failure.state==='unavailable';
    const status=projection&&failure.state==='active'?'已保存策略投影：固定优先级有效':labels[failure.state];
    return heading+`<div class="detail-facts">${fact('策略状态',status)}${fact('当前连续错误次数',!unavailable&&Number.isSafeInteger(failure.consecutive_failures)?String(failure.consecutive_failures):'未知')}${fact(projection?'投影固定优先级':'当前路由固定优先级',unavailable?'未知':failure.active_priority==null?'未生效':preciseInteger(failure.active_priority))}${fact('触发时间',unavailable?'未知':failure.triggered_at || '暂无')}${fact('到期时间',unavailable?'未知':failure.expires_at || '暂无')}${fact('触发错误',unavailable?'未知':triggerText)}</div>`+
      (unavailable?notice((failure.reason_code==='no_loaded_snapshot'?'暂无已加载的网关配置；当前路由策略状态未知。':'无法读取或确定此视图的错误状态；不能据此认定计数为零或固定优先级未生效。')+(failure.reason_code?' 原因代码：'+escapeHtml(failure.reason_code):''),'warning'):'');
  };
  return renderView(loaded,'错误优先级状态 · 已加载配置（当前路由）',false)+
    (JSON.stringify(saved)!==JSON.stringify(loaded)?notice('已保存配置的策略状态与已加载配置不同。下方仅为已保存策略投影，不代表当前网关路由。')+renderView(saved,'错误优先级状态 · 已保存策略投影',true):'')+
    notice('只统计策略匹配的错误；普通成功会清除连续计数，生效中的固定优先级不受成功影响，且不会延长到期时间。')+
    `<div class="actions">${button('配置错误策略','provider-failure-policy',id,'small')}${button('重置错误状态','provider-failure-reset',id,'small danger')}</div>`;
}
function quotaSuspensionCard(provider) {
  const views=provider.quota_suspension?.views;
  if(views?.loaded?.state==='suspended')return fact('额度路由','已自动暂停')+(views.loaded.persistence==='pending'?notice('暂停状态保存失败，正在重试；保存成功前无法保证重启后仍受保护。','warning'):'');
  if(!views?.loaded || views.loaded.state==='unavailable')return fact('额度路由（当前）','状态不可用')+(views?.file?.state==='suspended'?fact('额度路由（已保存）','已自动暂停'):'');
  if(views?.file?.state==='suspended' && views.loaded.state!=='suspended')return fact('额度路由（已保存）','已自动暂停');
  return '';
}
function providerQuotaSuspension(data,id) {
  const selected=data.quota_suspension, loaded=selected?.views?.loaded, saved=selected?.views?.file || selected;
  const labels={suspended:'因额度耗尽暂停路由',available:'未因额度暂停',manually_resumed:'已手动恢复',unsupported:'不支持自动额度暂停',unavailable:'状态不可用'};
  const renderView=(status,title)=>{
    const heading=`<h3 class="subheading">${escapeHtml(title)}</h3>`;
    if(!status||!Object.hasOwn(labels,status.state))return heading+notice('无法确定额度暂停状态，请刷新重试。','warning');
    return heading+`<div class="detail-facts">${fact('额度路由状态',labels[status.state])}${status.state==='suspended'?fact('暂停时间',status.suspended_at || '未知')+fact('额度周期',status.window || '未知')+fact('下次检查',status.next_check_at || '未知'):''}</div>`+
      (status.state==='unavailable'?notice('无法读取此配置视图的暂停状态。'+(status.reason_code?' 原因代码：'+escapeHtml(status.reason_code):''),'warning'):'')+
      (status.state==='suspended' && status.persistence==='pending'?notice('运行中的守护进程已暂停路由，但保存暂停状态失败，正在重试。保存成功前无法保证重启后仍受保护。','warning'):'')+
      (status.state==='available'?notice('此视图未暂停路由；这不代表已确认上游额度可用。'):'')+
      (status.state==='suspended' && status.latest_check && status.latest_check.outcome!=='completed'?notice('最近额度检查未成功，继续保持暂停。'+(status.latest_check.reason_code?' 原因代码：'+escapeHtml(status.latest_check.reason_code):''),'warning'):'');
  };
  return renderView(loaded,'额度暂停 · 已加载配置（当前路由）')+
    (JSON.stringify(saved)!==JSON.stringify(loaded)?renderView(saved,'额度暂停 · 已保存配置投影'):'')+
    ((loaded?.state==='suspended'||saved?.state==='suspended')?notice('恢复不会验证上游额度，也不会启用已停用的接入；新的确认额度拒绝仍会再次暂停。','warning')+`<div class="actions">${button('手动恢复额度路由','provider-quota-resume',id,'small')}</div>`:'');
}
async function providerDetail(id) {
  const generation=openDialog(providerName(id),'<div class="loading">正在读取接入详情…</div>','PROVIDER');
  try {
    const [data,inputs]=await Promise.all([read('provider inspect',[id]),read('provider input list',[id]).catch(()=>null)]);
    if(generation!==state.dialogGeneration)return;
    const p=data.provider;
    $('dialog-content').innerHTML=`<div class="actions">${button('编辑信息','provider-edit',id,'primary','settings')}${button('配置授权','provider-auth',id,'','key')}${button('添加模型','model-add',id,'','plus')}</div><div class="detail-facts">${fact('本地 ID',id)}${fact('集成类型',serviceName(p))}${fact('授权',p.auth?'已配置 · 上游未验证':'尚未配置')}${fact('账户身份',data.identity || '未知')}${fact('订阅计划',p.subscription?.plan || '未记录')}${fact('续费日期',dateValue(data.renewal) || '未知')}</div>${providerQuotaSuspension(data,id)}${quotaSection(data,id)}${inputs?.inputs?.length?detail(inputs,'查看额度输入及新鲜度'):''}${detail(data,'查看继承、覆盖值、端点与完整详情')}<h3 class="subheading">更多操作</h3><div class="actions">${button('高级编辑','provider-advanced',id,'small')}${button('移除接入','provider-remove',id,'small danger')}</div>`;
    $('dialog-content').insertAdjacentHTML('beforeend',providerFailureState(data,id));
  }catch(error){if(generation===state.dialogGeneration)$('dialog-content').innerHTML=notice(escapeHtml(error.message),'error')+notice('接入检查失败，错误计数与固定优先级状态未知。','warning')+`<div class="actions">${button('配置错误策略','provider-failure-policy',id)}${button('重置错误状态','provider-failure-reset',id,'danger')}</div>`;}
}
async function providerQuota(id) {
  const generation=openDialog(`查询 ${providerName(id)} 额度`,'<div class="loading">正在读取保留的额度记录…</div>','QUOTA');
  const draw=async message=>{
    let data;
    try { data=await read('provider inspect',[id]); }
    catch(error){if(generation===state.dialogGeneration)$('dialog-content').innerHTML=notice(escapeHtml(error.message),'error');return;}
    if(generation!==state.dialogGeneration)return;
    $('dialog-content').innerHTML=`${message?`<div role="status">${message}</div>`:''}${quotaSection(data,id,'query')}`;
    const run=$('quota-run');
    run?.addEventListener('click',async()=>{
      if(state.busy)return;
      state.busy=true; run.disabled=true; run.textContent='正在查询…';
      let message='';
      try {
        const response=await execute('provider refresh',[id],{scope:['quota']},{});
        const check=response.body.data?.checks?.[0];
        const ok=isSuccess(response) && check?.outcome==='completed';
        message=notice(escapeHtml(ok?'查询完成，以下为最新读数。':check?.reason_code==='unsupported_source'?'此接入没有支持的额度查询源。':`查询未成功：${resultMessage(response)}。以下保留上次记录。`),ok?'':'warning');
        await refresh();
      } catch(error) { message=notice(escapeHtml(error.message),'error'); }
      finally { state.busy=false; }
      await draw(message);
    });
  };
  await draw();
}
async function refreshAllQuotas() {
  const targets=(state.providers || []).filter(provider=>{const kind=provider.observations?.billing_kind;return Boolean(kind) && kind!=='unknown';});
  if (!targets.length) { toast('没有可查询额度的接入。'); return; }
  if (state.busy) { toast('正在处理当前操作，请稍候。'); return; }
  state.busy=true;
  const control=document.querySelector('[data-action="provider-quota-all"]');
  if (control) { control.disabled=true; control.textContent='正在查询…'; }
  const results=[];
  for (const provider of targets) {
    try {
      const response=await execute('provider refresh',[provider.id],{scope:['quota']},{});
      const check=response.body.data?.checks?.[0];
      results.push([provider.id,isSuccess(response) && check?.outcome==='completed']);
    } catch(_) { results.push([provider.id,false]); }
  }
  await refresh();
  state.busy=false;
  const failed=results.filter(([,ok])=>!ok).map(([provider])=>provider);
  toast(failed.length ? `已查询 ${results.length} 个接入；${failed.length} 个未成功：${failed.join('、')}` : `已查询 ${results.length} 个接入，全部成功。`);
}
let loginPoll;
function stopLoginPolling() { clearTimeout(loginPoll); loginPoll=null; }
const loginErrors = {
  saved_not_active:'登录设置已保存，但运行状态尚未同步。请刷新检查，避免重复创建。',
  native_not_installed:'未找到 Codex。请安装官方 Codex CLI 后重试。',
  native_login_unsupported:'当前 Codex 不支持所需的登录接口。请更新官方 Codex CLI 后重试。',
  native_ambient_login_not_adopted:'此工具已有其他登录。请选择独立认证空间，避免覆盖现有授权。',
  native_scope_conflict:'此认证空间已被其他接入使用，请选择独立认证空间。',
  acquisition_in_progress:'另一个授权正在进行，请完成或取消后重试。',
  identity_mismatch:'登录账号与原账号不同，未替换接入设置。请为新账号添加接入；原认证空间需要重新登录恢复。',
  inputs_changed:'登录期间配置发生了变化，未覆盖新配置。请刷新后重新登录。',
  login_failed:'Codex 未能完成登录。可重试，或改用设备码登录。',
  login_expired:'登录已超时，请重新开始。',
  login_unavailable:'无法连接 Codex 认证进程。请重试并检查本机 Codex 是否可运行。',
  daemon_required:'本地服务已停止，请重新打开 tmax Web。',
};
async function codexLogin(id) {
  stopLoginPolling();
  const generation=openDialog('登录 Codex', '<div class="loading">正在读取授权状态…</div>', 'CODEX SIGN-IN');
  const current=()=>generation===state.dialogGeneration && $('dialog').open;
  const pending=p=>['starting','waiting','cancelling'].includes(p.state);
  let progress;
  const sourceOptions=()=>[['@new','独立认证空间（推荐）'],...Object.entries(state.config.agents).filter(([,a])=>a.agent==='codex').map(([key])=>[key,`已有 Codex 配置：${key}`])];
  const failure=response=>new Error(loginErrors[response.body?.code] || resultMessage(response));
  const showError=message=>{if(current())$('login-feedback').innerHTML=notice(escapeHtml(message),'error');};
  const schedule=()=>{stopLoginPolling();if(current() && pending(progress))loginPoll=setTimeout(poll,1500);};
  async function poll() {
    if(!current())return;
    try {
      const previous=progress?.state;
      const response=await read('provider login-status',[id]);
      if(!current())return;
      const changed=JSON.stringify(progress)!==JSON.stringify(response);
      progress=response;
      if(previous!==progress.state && ['succeeded','incomplete'].includes(progress.state))await refresh();
      if(changed)draw();
    } catch(error) {showError(error.message);}
    schedule();
  }
  function draw() {
    if(!current())return;
    const active=pending(progress);
    const options=sourceOptions();
    if(progress.via && progress.path && !options.some(([key])=>key===progress.via))options.push([progress.via,'上次登录的认证空间']);
    const savedSource=state.config.providers[id]?.auth?.via || progress.via;
    const initialSource=options.some(([key])=>key===savedSource)?savedSource:'@new';
    const titles={starting:'正在准备登录',waiting:'等待你完成登录',cancelling:'正在取消',succeeded:'登录已完成',cancelled:'登录已取消',expired:'登录已超时',failed:'登录未完成',incomplete:'登录已保存，需检查运行状态',interrupted:'上次登录被中断',idle:'连接 ChatGPT 账号'};
    const message=loginErrors[progress.code] || (progress.state==='interrupted'?'请通过原认证空间重新登录，恢复授权。':progress.message);
    const uncertain=progress.native_authorization_may_have_changed && !active && progress.state!=='succeeded';
    $('dialog-content').innerHTML=`<div class="login-status" role="status"><h3>${escapeHtml(titles[progress.state] || '授权状态未知')}</h3>${progress.account?.email?`<p>${escapeHtml(progress.account.email)}${progress.account.plan?' · '+escapeHtml(progress.account.plan):''}</p>`:''}</div>`+
      (message?notice(escapeHtml(message),progress.state==='cancelled'?'':'warning'):'')+
      (active?`<p class="form-intro">在 OpenAI 登录页面完成授权，完成后这里会自动更新。</p>${progress.user_code?`<div class="login-code"><span>设备码</span><strong>${escapeHtml(progress.user_code)}</strong></div><p class="muted">设备码登录需要账号允许此方式。</p>`:''}<div class="actions">${progress.authorization_url?'<a id="login-link" class="btn primary" target="_blank" rel="noopener noreferrer">打开登录页面</a><button type="button" id="login-copy" class="btn">复制登录链接</button>':''}<button type="button" id="login-cancel" class="btn" ${progress.state==='cancelling'?'disabled':''}>取消登录</button></div><p class="muted">关闭此窗口后登录仍会继续。返回“配置授权”可查看进度。</p>`:
      `<p class="form-intro">通过 Codex 官方组件登录。认证由 Codex 保存和刷新。</p>${progress.state==='succeeded'?notice('登录结果已保存。模型权限和实际调用尚未验证。')+`<div class="actions">${button('配置模型','navigate','models','soft')}${progress.via?button('查看工具配置','agent-detail',progress.via):''}</div>`:''}${field('login-source','认证空间',initialSource,{options})}<p id="login-scope" class="muted"></p>${field('login-method','登录方式','browser',{options:[['browser','浏览器登录'],['device','设备码登录']]})}<div class="form-actions"><button type="button" id="login-start" class="btn primary">${progress.state==='succeeded'?'重新登录':'开始登录'}</button></div>`)+
      (uncertain?notice('此次操作可能已改变所选 Codex 空间的认证。若未完成保存，请通过同一空间重新登录恢复。','warning'):'')+
      (progress.path?`<details><summary>认证空间与状态详情</summary><p class="mono">${escapeHtml(progress.path)}</p><p>认证与刷新：Codex · 工作区身份：未验证</p>${detail(progress,'查看状态详情')}</details>`:'')+'<div id="login-feedback" role="alert"></div>';
    if(progress.authorization_url) {
      const url=new URL(progress.authorization_url);
      if(url.protocol==='https:' && ['auth.openai.com','chatgpt.com'].includes(url.hostname))$('login-link').href=url.href;
      $('login-copy').onclick=async()=>{try{await navigator.clipboard.writeText(url.href);toast('登录链接已复制');}catch(_){showError('无法复制，请使用“打开登录页面”。');}};
    }
    if(active) {
      $('login-cancel').onclick=async()=>{
        $('login-cancel').disabled=true;
        try {const result=await execute('provider login-cancel',[id],{attempt:[progress.attempt]});if(!isSuccess(result))throw failure(result);if(current()){progress=result.body.data;draw();schedule();}}
        catch(error){showError(error.message);if(current())$('login-cancel').disabled=false;}
      };
    } else {
      const describe=()=>{$('login-scope').textContent=value('login-source')==='@new'?'创建独立 Codex 配置，登录成功后保存为工具配置。现有 Codex 登录不受影响。':`登录将更新此空间及共享它的工具：${state.config.agents[value('login-source')]?.scope || progress.path || ''}`;};
      $('f-login-source').onchange=describe;describe();
      $('login-start').onclick=async()=>{
        const source=value('login-source');const args={method:[value('login-method')],...(source==='@new'?{'new-codex':['true']}:{via:[source]})};
        $('login-start').disabled=true;
        try {
          const result=await execute('provider login-start',[id],args,{revision:state.revision});
          if(!isSuccess(result))throw failure(result);
          if(current()){progress=result.body.data;draw();schedule();}
        }catch(error){showError(error.message);if(current())$('login-start').disabled=false;}
      };
    }
  }
  try {progress=await read('provider login-status',[id]);if(current()){draw();schedule();}}
  catch(error){if(current())$('dialog-content').innerHTML=notice(escapeHtml(error.message),'error');}
}

function providerAuth(id) {
  const p=state.config.providers[id];const integration=state.integrations.find(i=>i.id===p?.integration);
  const keySupported=integration?.authentication_methods.includes('api-key');
  if(p?.integration==='codex-subscription' || integration?.id==='codex-subscription'){codexLogin(id);return;}
  if(!keySupported){openOperation('provider login',[id]);return;}
  formDialog('配置 '+providerName(id)+' 的授权','密钥提交后保存在本机，由系统用户权限保护。输入框会在提交或关闭后清空。',
    field('key','接入 API Key','',{type:'password',required:true,placeholder:'输入上游提供商提供的密钥'})+notice('保存授权不会自动查询上游或启动网关。'),()=>({operation:'provider key set',operands:[id],options:{key:value('key')}}),{success:'授权已保存，仍需按实际使用结果验证。'});
}
function modelForm(id='', provider='') {
  const editing=!!id;const config=editing?modelConfig(id):null;
  if(!Object.keys(state.config.providers).length){openDialog('先添加接入',empty('模型需要归属一个接入','添加接入后，即可登记具体模型。',button('添加接入','provider-add','','primary')));return;}
  formDialog(editing?'编辑模型':'添加模型',editing?'优先级影响候选模型排序；数值越大，越优先。':'登记上游提供商提供的准确模型 ID，不会发送推理请求。',
    (editing?field('qualified','模型引用',id,{readonly:true}):field('provider','所属接入',provider || Object.keys(state.config.providers)[0],{required:true,options:Object.keys(state.config.providers).map(p=>[p,providerName(p)])})+field('model','上游模型 ID','',{required:true,placeholder:'例如：deepseek-chat'}))+
    '<div class="form-grid">'+field('name','显示名称',config?.overrides?.name ?? '',{help:'留空表示显式空名称；恢复继承请使用下方操作。'})+field('priority','基础优先级',config?.priority ?? 0,{type:'number',required:true})+'</div>'+field('enabled','模型状态',String(config?.enabled ?? true),{options:[['true','启用'],['false','停用']]})+(editing?`<div class="actions">${button('恢复名称继承','model-inherit',id,'small')}${button('高级设置 / 优先级规则','model-advanced',id,'small')}${button('移除模型','model-remove',id,'small danger')}</div>`:''),()=>({operation:editing?'model update':'model add',operands:[editing?id:value('provider')+'/'+value('model').trim()],args:{set:['overrides.name',value('name'),'priority',value('priority'),'enabled',value('enabled')]}}));
}
const aliasEffortProtocols=['chat-completions','responses'];
function aliasForm(encoded='') {
  const [id]=encoded?JSON.parse(encoded):[];
  const current=id?modelAlias(id):null;
  const models=(state.models || []).filter(m=>m.kind==='concrete');
  const declaredProtocols=new Set(current?.protocols || [Object.keys(protocolNames).find(protocol=>models.some(m=>(m.published_protocols || []).includes(protocol))) || 'responses']);
  const reference=JSON.stringify([id]);
  const currentEfforts=current?.candidate_reasoning_effort || {};
  const protocolInputs=()=>[...document.querySelectorAll('#dialog-content [name=protocol]')];
  const checkedProtocols=()=>protocolInputs().filter(input=>input.checked).map(input=>input.value);
  const supportsEffort=protocols=>protocols.some(protocol=>aliasEffortProtocols.includes(protocol));
  const effortDraft=new Map(Object.entries(currentEfforts));
  const captureEfforts=()=>document.querySelectorAll('[name=candidate-effort]').forEach(input=>{const effort=input.value.trim();if(effort)effortDraft.set(input.dataset.candidate,effort);else effortDraft.delete(input.dataset.candidate);});
  formDialog(id?'编辑网关入口':'新建网关入口','网关入口是工具里能选择的名字，引用一个或多个已有模型。入口声明一个或多个原生协议，来源模型按顺序参与选择；高级选项可设置回退、连续性和每个来源的推理强度。',
    '<div class="form-grid">'+field('id','入口名',id || '',{required:true,readonly:!!id,placeholder:'例如：coding'})+'<div class="field"><span>原生协议 <span class="required">*</span></span><div class="checklist" role="group" aria-label="原生协议">'+Object.entries(protocolNames).map(([protocol,label])=>`<label><input type="checkbox" name="protocol" value="${escapeHtml(protocol)}" ${declaredProtocols.has(protocol)?'checked':''}><span>${escapeHtml(label)}</span></label>`).join('')+'</div><small>一条路由可声明一个或多个原生协议；由客户端配置选择协议，网关不会自动切换或转换。优先选择上游已声明的 Responses。</small></div></div><h3 class="subheading">候选模型</h3><div id="candidates" class="checklist"></div>'+
    field('continuity','会话连续性',current?.continuity || '',{options:[['','默认会话连续性'],['session','会话连续性'],['stateless','无状态完整上下文']],help:'错误回退仅允许显式选择无状态，且请求必须携带完整上下文；不会迁移已经建立的会话或跨接入转发上游资源引用。'})+
    '<h3 class="subheading">请求错误回退</h3>'+field('fallback-mode','回退策略',current?.fallback?'configured':'absent',{options:[['absent','不配置 / 清除回退'],['configured','明确配置回退']]})+
    '<div id="fallback-fields">'+failureConditionFields('fallback',current?.fallback)+notice('仅在成功响应尚未开始时，按当前优先级选择下一个未尝试的接入；同一请求不会重复尝试同一接入。成功响应一旦开始（包括流式响应），后续中断也不会自动重试或切换。')+notice(failureAmbiguityWarning,'warning')+'</div>'+
    (id?`<div class="actions">${button('查看共同能力','alias-detail',reference,'small')}${button('查看选择依据','alias-explain',reference,'small')}${button('移除入口','alias-remove',reference,'small danger')}</div>`:''),()=>{
      const protocols=checkedProtocols();if(!protocols.length)throw Error('请至少选择一个原生协议。');
      const candidates=[...document.querySelectorAll('[name=candidate]:checked')].map(i=>i.value);if(!candidates.length)throw Error('请至少选择一个候选模型。');
      captureEfforts();
      const args={protocol:protocols,candidate:candidates};
      const set=candidates.filter(candidate=>effortDraft.has(candidate)).map(candidate=>`${candidate}=${effortDraft.get(candidate)}`);
      const clear=candidates.filter(candidate=>Object.hasOwn(currentEfforts,candidate)&&!effortDraft.has(candidate));
      if(!supportsEffort(protocols)&&set.length)throw Error('所选的协议不支持候选推理强度覆盖；请重新勾选 Chat Completions 或 Responses，清除对应覆盖后再保存。');
      if(set.length)args['candidate-reasoning-effort']=set;
      if(clear.length)args['clear-candidate-reasoning-effort']=clear;
      const fields=[],clearFields=[];
      if(value('continuity'))fields.push('continuity',value('continuity'));else if(current?.continuity)clearFields.push('continuity');
      if(value('fallback-mode')==='configured'){
        if(value('continuity')!=='stateless')throw Error('请求错误回退要求显式选择“无状态完整上下文”；已有会话不能迁移。');
        fields.push(...failureConditionArguments('fallback','fallback',clearFields));
      }else if(current?.fallback)clearFields.push('fallback');
      if(fields.length)args.set=fields;
      if(clearFields.length)args.clear=clearFields;
      return {operation:id?'model alias update':'model alias add',operands:[value('id').trim()],args};
    });
  bindPolicyFields('fallback-mode','fallback-fields');
  const update=()=>{
    const protocols=checkedProtocols();
    captureEfforts();
    const prior=[...document.querySelectorAll('[name=candidate]')];const selectedCandidates=new Set(prior.length?prior.filter(input=>input.checked).map(input=>input.value):current?.candidates || []);
    const showEffort=supportsEffort(protocols);
    $('candidates').innerHTML=models.length?models.map(m=>{
      const supported=(m.published_protocols || []).some(protocol=>protocols.includes(protocol));const selected=selectedCandidates.has(m.id);
      const effort=effortDraft.get(m.id) || '';
      return `<div class="candidate-setting"><label><input type="checkbox" name="candidate" value="${escapeHtml(m.id)}" ${selected?'checked':''} ${!supported&&!selected?'disabled':''}><span>${escapeHtml(m.id)}${!supported&&protocols.length?'<small class="label-note">此模型未发布所选的任何协议，保存时仍需通过完整校验</small>':''}</span></label>${showEffort?`<label class="field candidate-effort"><span>推理强度覆盖</span><input type="text" name="candidate-effort" data-candidate="${escapeHtml(m.id)}" value="${escapeHtml(effort)}" placeholder="留空表示不覆盖" ${selected?'':'disabled'} autocomplete="off"><small>使用该具体模型有效能力元数据支持的值。</small></label>`:''}</div>`;
    }).join(''):notice('还没有具体模型，请先添加模型。','warning');
    $('candidates').querySelectorAll('[name=candidate]').forEach(checkbox=>checkbox.addEventListener('change',()=>{const input=checkbox.closest('.candidate-setting')?.querySelector('[name=candidate-effort]');if(input)input.disabled=!checkbox.checked;}));
  };
  protocolInputs().forEach(input=>input.addEventListener('change',update));update();
}

function gatewayEntryStatusRow(step) {
  return `<div class="list-row split"><div class="grow"><strong>${step.done?'✓':'□'} ${escapeHtml(step.title)}</strong>${step.detail?`<small class="label-note">${escapeHtml(step.detail)}</small>`:''}</div>${step.action || ''}</div>`;
}
function gatewayEntryStatus(name, modelId='') {
  const alias=modelAlias(name);
  if(!alias) { toast('入口已不存在，请刷新后重试。'); return; }
  const gateway=gatewayStatus();
  const usage=routeUsage(name);
  if(alias.enabled===false) {
    openDialog(`网关入口：${name}`,`<p class="form-intro">这个入口已停用，不会被网关提供，也不会出现在工具的模型选择中。</p><div class="actions">${button('管理入口','alias-edit',JSON.stringify([name]),'small primary')}${gateway.configured?button('打开网关','navigate','gateway','small'):''}</div>`,'GATEWAY ENTRY');
    return;
  }
  const steps=[];
  steps.push({done:true,title:'网关入口已保存',detail:`${name} ← ${entrySources(alias).join('、')} · ${(alias.protocols || []).map(protocol=>protocolNames[protocol] || protocol).join('、') || '未声明协议'}`});
  if(!gateway.configured) {
    steps.push({done:false,title:'配置网关',detail:'还没有保存监听地址和共享密钥。',action:button('配置网关','gateway-entry-setup',JSON.stringify([name,modelId]),'small primary')});
  } else if(!gateway.known) {
    steps.push({done:false,title:'检查网关状态',detail:'网关已配置，但当前无法读取运行状态。',action:button('检查网关','gateway-entry-setup',JSON.stringify([name,modelId]),'small primary')});
  } else if(!gateway.running) {
    steps.push({done:false,title:'启动网关',detail:'网关已配置但还没有启动，入口暂时不能连接。',action:button('启动网关','gateway-entry-setup',JSON.stringify([name,modelId]),'small primary')});
  } else {
    steps.push({done:gateway.ready,title:'网关已启动',detail:gateway.ready?'服务报告已就绪':'服务已启动，但还没有报告就绪。',action:gateway.ready?'':button('检查网关','gateway-entry-setup',JSON.stringify([name,modelId]),'small')});
  }
  const loadedRevision=state.runtime?.gateway?.config_revision;
  if(loadedRevision && state.revision && loadedRevision!==state.revision) {
    steps.push({done:false,title:'网关配置待重载',detail:'网关进程还没有加载最新配置；请检查网关或重启。',action:button('检查网关','gateway-entry-refresh',JSON.stringify([name,modelId]),'small')});
  }
  if(usage.length) {
    steps.push({done:true,title:'工具已配置此入口',detail:usage.map(item=>`${item.target}/${item.entry}`).join('、')});
  } else {
    steps.push({done:false,title:'在工具中使用',detail:'入口已经保存；是否修改工具配置是单独一步。',action:button('在工具中使用','navigate','agents','small')});
  }
  const blockers=entryBlockers(alias);
  const body=`<p class="form-intro">入口是工具和客户端选择的名字；保存它不会启动网关，也不会修改工具配置。</p>`+
    (blockers.length?notice('来源模型还不可用：'+blockers.map(escapeHtml).join('；'),'warning'):'')+
    `<div class="panel"><div class="panel-body">${steps.map(gatewayEntryStatusRow).join('')}</div></div>`+
    `<div class="actions">${button('管理入口','alias-edit',JSON.stringify([name]),'small')}${gateway.configured?button('打开网关','navigate','gateway','small soft'):''}</div>`;
  openDialog(`网关入口：${name}`,body,'GATEWAY ENTRY');
}
function gatewayEntryManage(modelId) {
  const entries=entriesForModel(modelId);
  if(!entries.length) { gatewayEntryForm(modelId); return; }
  const rows=entries.map(alias=>{
    const status=gatewayEntryState(alias);
    return `<div class="list-row split"><div class="grow"><h3>${escapeHtml(alias.id)}</h3><small class="label-note mono">${escapeHtml((alias.candidates || []).join('、'))}</small><div class="detail-facts">${fact('状态',status.label)}${fact('协议',(alias.protocols || []).map(protocol=>protocolNames[protocol] || protocol).join('、') || '未声明')}</div></div><div class="actions">${button('状态与下一步','gateway-entry-status',JSON.stringify([alias.id,modelId]),'small')}${button('管理','alias-edit',JSON.stringify([alias.id]),'small soft')}</div></div>`;
  }).join('');
  openDialog(`${modelId} 的网关入口`, `<p class="form-intro">这个模型已经通过以下入口提供。工具里选择的是入口名，不是原始模型编号。</p><div class="panel"><div class="panel-body">${rows}</div></div>`,'GATEWAY ENTRY');
}
function gatewayEntryForm(modelId='') {
  const models=(state.models || []).filter(model=>model.kind==='concrete');
  if(!models.length) {
    openDialog('先添加模型',empty('还没有可用的具体模型','先添加接入并登记模型，再把它通过网关提供。',button('添加模型','model-add','','primary')),'GATEWAY ENTRY');
    return;
  }
  if(modelId) {
    const existing=entriesForModel(modelId);
    if(existing.length) { gatewayEntryManage(modelId); return; }
  }
  const available=models.filter(model=>entryProtocols(model.id).length);
  if(!available.length) {
    openDialog('通过网关使用',empty('还没有支持协议的模型','请先检查接入端点和模型协议，再创建网关入口。',button('去接入','navigate','providers','primary')),'GATEWAY ENTRY');
    return;
  }
  const fresh=available.find(model=>!entriesForModel(model.id).length);
  if(!modelId && !fresh) {
    openDialog('网关入口', `<p class="form-intro">所有可用的具体模型都已经有网关入口。工具里选择入口名即可；需要新增来源或另一个名字时，请从入口管理中编辑。</p><div class="actions">${button('打开网关','navigate','gateway','small primary')}</div>`,'GATEWAY ENTRY');
    return;
  }
  const sourceOptions=available.filter(model=>!entriesForModel(model.id).length);
  const selected=modelId || fresh.id;
  const protocols=entryProtocols(selected);
  if(!protocols.length) {
    openDialog('通过网关使用',empty('这个模型还没有可用协议','请先检查接入端点和模型协议，再创建网关入口。',button('管理模型','model-edit',selected,'primary')),'GATEWAY ENTRY');
    return;
  }
  const fields=`<div class="form-grid">${field('source','来源模型',selected,{required:true,options:sourceOptions.map(model=>[model.id,`${model.id} · ${(model.published_protocols || []).map(protocol=>protocolNames[protocol] || protocol).join('/') || '无协议'}`]),help:'只引用已有模型，不复制模型；已经有入口的模型不会重复列出。'})}${field('name','网关入口名',suggestedEntryName(selected),{required:true,help:'工具里显示的名字。默认使用模型名；重名时建议加接入前缀，可自行修改。'})}</div><div id="entry-existing"></div>`+
    `<div class="field"><span>原生协议 <span class="required">*</span></span><div class="checklist" role="group" aria-label="网关入口协议">${protocols.map(protocol=>`<label><input type="checkbox" name="entry-protocol" value="${escapeHtml(protocol)}" checked><span>${escapeHtml(protocolNames[protocol] || protocol)}</span></label>`).join('')}</div><small>客户端和工具使用其中一种协议；网关不会在协议之间转换。</small></div>`+
    notice('保存只创建网关入口；不会启动网关，也不会修改任何工具配置。')+
    notice('原始模型编号仍可由知道地址和共享密钥的客户端直接调用，网关入口不是权限控制。')+
    `<div class="actions">${button('高级：手动创建多来源入口','alias-add','','small')}</div>`;
  formDialog('通过网关使用','给已有模型起一个工具能选择的名字。一个入口默认只指向这个模型；需要多个来源时，保存后可在管理入口中添加。',fields,()=>{
    const source=value('source').trim();
    const name=value('name').trim();
    if(!name)throw Error('请填写网关入口名。');
    if(modelAlias(name))throw Error(`网关入口名“${name}”已存在，请换一个名字。`);
    if(entriesForModel(source).length)throw Error('这个模型已经有网关入口，请先打开已有入口管理，避免重复创建。');
    const selectedProtocols=[...document.querySelectorAll('[name=entry-protocol]:checked')].map(input=>input.value);
    if(!selectedProtocols.length)throw Error('请至少选择一个原生协议。');
    return {operation:'model alias add',operands:[name],args:{protocol:selectedProtocols,candidate:[source]}};
  },{submit:'保存入口',success:'网关入口已保存。',onSaved:async(request)=>{await gatewayEntryStatus(request.operands[0],request.args.candidate[0]);}});
  let nameEdited=false;
  const update=()=>{
    const source=value('source');
    const suggestions=entryProtocols(source);
    const existing=$('entry-existing');
    if(existing)existing.innerHTML=entriesForModel(source).length?notice(`这个模型已经有网关入口：${entriesForModel(source).map(alias=>escapeHtml(alias.id)).join('、')}。请先打开已有入口管理，避免重复创建。`,'warning'):'';
    const group=document.querySelector('[aria-label="网关入口协议"]');
    if(group)group.innerHTML=suggestions.length?suggestions.map(protocol=>`<label><input type="checkbox" name="entry-protocol" value="${escapeHtml(protocol)}" checked><span>${escapeHtml(protocolNames[protocol] || protocol)}</span></label>`).join(''):'<p class="muted">这个模型还没有可用协议。</p>';
  };
  $('f-name').addEventListener('input',()=>{nameEdited=true;});
  $('f-source').addEventListener('change',()=>{
    const source=value('source');
    if(!nameEdited)$('f-name').value=suggestedEntryName(source);
    update();
  });
  update();
}

function nativePathKey(path) {
  const text=String(path || '').replaceAll('\\','/').replace(/^\/\/\?\//,'').replace(/\/+$/,'');
  return /^[a-z]:\//i.test(text) || text.startsWith('//')?text.toLowerCase():text;
}
function agentForm(agent='') {
  let suggested='';
  const suggest=kind=>{let id=kind+'-main',n=2;while(Object.hasOwn(state.config.agents,id))id=kind+'-'+n++;return id;};
  const registered=(kind,path)=>(state.agents || []).find(t=>t.agent===kind && nativePathKey(t.path)===nativePathKey(path));
  const generation=formDialog('添加工具配置','选择编程工具和配置目录，保存后继续选择模型。此处只登记配置；应用到工具时才会修改文件。',
    field('agent','编程工具',agent || 'codex',{required:true,options:agentTypes.map(a=>[a[0],a[1]])})+
    '<section class="tool-discovery" aria-label="本地配置检测"><div class="actions"><h3 class="grow">本地配置目录</h3><button type="button" class="btn text small" id="agent-rescan">重新检测</button></div><div id="agent-discovery" aria-live="polite"></div></section>'+
    field('path','配置目录','',{required:true,placeholder:'选择检测结果，或直接填写配置目录',help:'DSH 须选择已有的 DSH_HOME 根目录（默认使用环境变量 DSH_HOME，否则为系统用户的 ~/.dsh）。应用会把模型服务写入该 home 下某个 profile 的设置（profiles/<profile>/cordis.patch.yml 的 llm-pi-ai providers），DSH 自带的适配器直接加载：默认写 desktop，没有则写 web，可用 agent apply --profile 指定。不需要安装任何插件，也不新建 profile、不改用户的其它 provider。其他目录可直接填写；相对路径以 tmax 配置目录为基准。'})+
    field('target','配置名称','',{required:true,placeholder:'例如：codex-main',help:'用于区分同一个工具的不同配置，可自行修改。'}),()=>{
      const duplicate=registered(value('agent'),value('path').trim());
      if(duplicate)throw Error('此目录已添加为“'+duplicate.target+'”，请打开已有配置。');
      return {operation:'agent add',operands:[value('target').trim()],args:{agent:[value('agent')],path:[value('path').trim()]}};
    },{submit:'保存并配置模型',success:'工具配置已保存，接下来选择模型来源。',onSaved:request=>agentDetail(request.operands[0])});
  let scan=0;
  const current=()=>generation===state.dialogGeneration && $('dialog').open;
  async function discover() {
    const sequence=++scan,kind=value('agent');
    $('agent-rescan').disabled=true;
    $('agent-discovery').innerHTML='<p class="muted" role="status">正在检查本机配置目录和工具版本…你也可以直接填写目录。</p>';
    try {
      const result=await read('agent discover',[],{agent:[kind]});
      if(!current() || sequence!==scan)return;
      const found=result.installations?.find(item=>item.agent===kind);
      if(!found)throw Error('未收到此工具的检测结果。');
      const installation=found.installation || {};
      const candidates=[...(found.scope_state==='available'?[{path:found.path,label:kind==='dsh'?'DSH 主目录':'当前配置目录'}]:[]),...(kind==='dsh'?[]:found.profiles || []).map(path=>({path,label:'其他配置目录'}))].filter((item,index,all)=>all.findIndex(other=>nativePathKey(other.path)===nativePathKey(item.path))===index);
      const version=installation.version?'检测到版本 '+installation.version:'未获取到工具版本';
      const advice=installation.state==='not_installed'?'未在本机命令路径中找到可执行文件。仍可登记目录并写入配置；安装后重新加载即可。':installation.version?`检测到版本 ${installation.version}；配置可写入，实际使用需重新加载工具。`:'未获取到工具版本；配置仍可写入。';
      $('agent-discovery').innerHTML=`<p class="muted">${escapeHtml(version)}</p><p class="muted">${escapeHtml(advice)}</p>`+
        (candidates.length?candidates.map((item,index)=>{
          const saved=registered(kind,item.path);
          return `<div class="discovery-candidate"><div class="grow"><strong>${escapeHtml(item.label)}</strong>${saved?badge('已添加'):''}<p class="mono">${escapeHtml(item.path)}</p>${saved?`<p class="muted">${escapeHtml(saved.target)}</p>`:''}</div>${saved?button('打开配置','agent-detail',saved.target,'small soft'):`<button type="button" class="btn small soft" data-discovered-path="${index}">使用此目录</button>`}</div>`;
        }).join(''):`<p class="discovery-empty">未找到可用配置目录。请先启动一次该工具，或在下方填写实际目录。</p>${found.path?`<p class="muted mono">已检查：${escapeHtml(found.path)}</p>`:''}`)+detail(result,'查看检测详情');
      $('agent-discovery').querySelectorAll('[data-discovered-path]').forEach(control=>{control.onclick=()=>{$('f-path').value=candidates[Number(control.dataset.discoveredPath)].path;$('f-target').focus();};});
    } catch(error) {
      if(current() && sequence===scan)$('agent-discovery').innerHTML=notice('检测未完成，可以重新检测或在下方手动填写目录。'+detail(error.message,'查看原因'),'warning');
    } finally {if(current() && sequence===scan)$('agent-rescan').disabled=false;}
  }
  const changeAgent=()=>{if(!value('target') || value('target')===suggested){suggested=suggest(value('agent'));$('f-target').value=suggested;}$('f-path').value='';discover();};
  $('f-agent').onchange=changeAgent;
  $('agent-rescan').onclick=discover;
  changeAgent();
}
// Projection rendering is presentation only: core owns the mapping; these
// helpers never derive levels, defaults, or alias capabilities.
const projectionStates={projected:['可完整映射','green'],partial:['部分映射','amber'],not_supported:['工具不支持档位声明',''],unavailable:['暂无可投影声明',''],blocked:['无法映射，将阻止写入','amber']};
const projectionReasons={native_reasoning_options_partial:'部分声明值不在该工具的档位词汇中，将被忽略，未映射值列在下方。',native_reasoning_options_unavailable:'该工具没有可写的原生推理档位声明字段。',native_reasoning_protocol_unsupported:'该原生协议不支持此工具的推理档位声明字段；此协议下不写入档位映射。',reasoning_disabled:'模型显式声明关闭推理（reasoning 为 false），不投影档位。',reasoning_options_unavailable:'模型未声明推理档位或别名没有共同的推理档位，没有可投影的档位。',native_projection_unavailable:'未生成该模型的投影信息，请以阻塞原因与检查结果为准。',native_metadata_unrepresentable:'声明的档位无法用该工具的原生词汇表示，会在写入原生配置前阻止应用。'};
function projectionLevels(fields) {
  const rows=[];
  if(fields?.thinkingLevelMap && typeof fields.thinkingLevelMap==='object')for(const [level,target] of Object.entries(fields.thinkingLevelMap))rows.push([level,target==null?'不支持（null）':String(target)]);
  if(fields?.reasoningEfforts && typeof fields.reasoningEfforts==='object')for(const [level,target] of Object.entries(fields.reasoningEfforts))rows.push([`reasoningEfforts · ${level}`,target===false?'不支持（false）':String(target)]);
  if(fields?.thinking && typeof fields.thinking==='object')rows.push([`thinking · ${fields.thinking.mode ?? '未知模式'}`,(fields.thinking.efforts||[]).join('、')||'未列出']);
  if(Array.isArray(fields?.variants))rows.push(['variants',fields.variants.map(v=>v?.id ?? JSON.stringify(v)).join('、')||'未列出']);
  for(const key of Object.keys(fields||{}))if(!['thinkingLevelMap','reasoningEfforts','thinking','variants'].includes(key))rows.push([key,JSON.stringify(fields[key])]);
  return rows.length?`<div class="detail-facts">${rows.map(([label,value])=>fact(label,value)).join('')}</div>`:'';
}
function inputProjectionBlock(input) {
  if(!input)return '';
  const labels={projected:'已映射',partial:'部分映射',unavailable:'未知，沿用工具回退',not_supported:'工具不支持输入声明',blocked:'无法表示，将阻止写入'};
  const reasons={native_input_not_supported:'该工具没有经过验证的原生输入能力声明字段。',input_modalities_unknown:'输入能力未知，不推断支持范围；重新应用时会撤回旧的受管声明，但工具默认值或非受管声明仍可能生效。',native_input_unrepresentable:'DSH 会将空输入列表解释为沿用原生配置，无法准确表示此能力声明。'};
  const message=reasons[input.reason_code]||(input.fields?.model_overrides?'Hermes 将图片能力映射到 supports_vision；文本处理由工具自身管理，无法禁用，也无法强制执行空输入集合。':input.message);
  return `<h4>输入能力</h4>${badge(labels[input.state]||input.state,input.state==='blocked'||input.state==='partial'?'amber':'')}${message?`<p class="muted">${escapeHtml(message)}</p>`:''}${projectionLevels(input.fields)}${input.omitted?.length?`<p class="label-note">未映射的输入类型：${escapeHtml(input.omitted.join('、'))}</p>`:''}`;
}
function projectionBlock(projection) {
  const p=projection && typeof projection==='object'?projection:{state:'unavailable',reason_code:'native_projection_unavailable'};
  const [label,tone]=projectionStates[p.state]||[p.state?`未知状态 ${p.state}`:'状态未知',''];
  const reason=p.reason_code?(projectionReasons[p.reason_code]||p.reason_code):'';
  const nested=p.protocols&&typeof p.protocols==='object'&&!Array.isArray(p.protocols)?`<p class="label-note">逐协议投影（上方档位字段为代表性协议的期望映射）：</p>${Object.entries(p.protocols).map(([protocol,sub])=>`<div class="list-row"><div class="grow"><strong>${escapeHtml(protocolNames[protocol]||protocol)}</strong>${projectionBlock(sub)}</div></div>`).join('')}`:'';
  return `<div class="projection-state"><h4>推理档位</h4>${badge(label,tone)}${reason?`<p class="muted">${escapeHtml(reason)}</p>`:''}${p.message?`<p class="muted">${escapeHtml(p.message)}</p>`:''}${projectionLevels(p.fields)}${Array.isArray(p.omitted)&&p.omitted.length?`<p class="label-note">未映射的声明值：${escapeHtml(p.omitted.join('、'))}</p>`:''}${inputProjectionBlock(p.input)}${nested}${detail(p,'查看投影原始字段')}</div>`;
}
function nativeProjectionSection(data) {
  const intro=notice('以下是应用后将写入的期望能力声明，不代表已应用或工具当前状态。别名输入取全部配置候选的共同能力；目标默认档位只在显式配置时写入，否则沿用工具当前档位。');
  if(!Array.isArray(data.native_projection))return `<h3 class="subheading">工具能力映射（期望能力）</h3>${intro}${notice('未能生成期望能力映射。请以阻塞原因与检查结果为准。','warning')}`;
  const entries=data.native_projection.map(entry=>{
    const source=entry.source?.provider==='tmax'?'tmax 本地网关':entry.source?.provider?providerName(entry.source.provider):'来源未知';
    const models=(entry.models||[]).map(m=>`<div class="list-row"><div class="grow"><strong>${escapeHtml(m.id)}</strong> <small class="label-note mono">${escapeHtml(entry.name)} · ${escapeHtml(protocolNames[m.protocol]||m.protocol)}</small>${projectionBlock(m.projection)}</div></div>`).join('');
    return `<div class="list-row split"><div><h3>${escapeHtml(entry.name)}</h3><small class="label-note">${escapeHtml(source)}</small></div></div>${models||'<p class="muted">尚未配置模型。</p>'}`;
  }).join('');
  return `<h3 class="subheading">工具能力映射（期望能力）</h3>${intro}${entries||'<p class="muted">尚未生成映射。</p>'}`;
}
function blockersSection(blockers) {
  const list=Array.isArray(blockers)?blockers:[];
  return list.length?`<h3 class="subheading">阻塞原因</h3>${list.map(b=>notice(escapeHtml(b.message||'存在未说明的阻塞原因。')+(b.code?` <span class="mono">${escapeHtml(b.code)}</span>`:''),'warning')).join('')}`:'';
}
async function modelDetail(id,protocol) {
  const generation=openDialog(id,'<div class="loading">正在读取模型详情…</div>','MODEL');
  try {
    const data=await read('model inspect',[id],protocol?{protocol:[protocol]}:{});
    if(generation!==state.dialogGeneration)return;
    if(data.kind==='alias') {
      const input=data.capabilities?.input;
      const matrix=agentTypes.filter(([agent])=>data.native_projection?.[agent]);
      const list=items=>Array.isArray(items)?(items.length?items.join('、'):'空集合（没有共同输入）'):'未知（未声明）';
      $('dialog-content').innerHTML=notice('别名只声明全部配置候选共同支持的输入能力，包括停用或暂不可用的候选；不跟随当前赢家，也不证明上游实际可用。')+
        `<div class="detail-facts">${fact('别名',data.definition.id)}${fact('原生协议',(data.definition.protocols || []).map(p=>protocolNames[p]||p).join('、')||'未声明')}${fact('能力投影协议',protocolNames[data.protocol]||data.protocol)}${fact('共同输入能力',list(input?.common))}${fact('目录来源',data.metadata?.source)}${fact('目录修订',data.metadata?.metadata_revision)}</div>`+
        `<h3 class="subheading">候选输入声明（有效值）</h3>`+(input?.candidates||[]).map(candidate=>`<div class="list-row"><div class="grow"><strong>${escapeHtml(candidate.model)}</strong><p>${escapeHtml(list(candidate.input))}</p></div></div>`).join('')+
        `<h3 class="subheading">各工具的期望能力映射</h3>`+matrix.map(([agent,name])=>`<div class="list-row"><div class="grow"><strong>${escapeHtml(name)}</strong>${projectionBlock(data.native_projection[agent])}</div></div>`).join('')+
        notice('候选或能力变化后，需要重新应用受影响的工具配置并重新加载工具。未知不代表不支持；旧的受管图片声明会在重新应用时撤回。')+detail(data,'查看检查结果与原始信息');
      return;
    }
    const meta=data.metadata||{};const effective=meta.effective||{};const catalog=meta.catalog||{};const overrides=meta.overrides||{};
    const reasoning=effective.reasoning;
    const options=Array.isArray(effective.reasoning_options)?effective.reasoning_options:[];
    const efforts=[...new Set(options.filter(o=>o?.type==='effort').flatMap(o=>Array.isArray(o.values)?o.values:[]))];
    const layer=key=>{const inCatalog=Object.hasOwn(catalog,key),inOverride=Object.hasOwn(overrides,key);return inCatalog&&inOverride?'目录与手动覆盖':inCatalog?'仅目录':inOverride?'仅手动覆盖':'未声明';};
    const catalogState={accepted:'已引用目录条目',missing_entry:'目录中无此模型条目',unavailable:'未启用目录'}[meta.catalog_state]||'未知';
    const declared=meta.overrides;
    const displayName=declared&&Object.hasOwn(declared,'name')?(declared.name===''?'（显式空名称）':declared.name):effective.name ?? '未声明';
    const matrix=data.native_projection&&typeof data.native_projection==='object'&&!Array.isArray(data.native_projection)?agentTypes.map(([agent,name])=>({name,projection:data.native_projection[agent]})).filter(entry=>entry.projection):[];
    $('dialog-content').innerHTML=gatewayEntrySection(id)+notice('此处只显示已保存的能力声明与期望映射，不代表工具当前生效状态。推理档位的默认值只在 Agent 目标默认显式配置时由 tmax 写入；未配置时沿用工具当前档位。')+
      `<div class="detail-facts">${fact('模型引用',data.qualified_model)}${fact('显示名称',displayName)}${fact('模型状态',data.configuration?(data.configuration.enabled===false?'已停用':'已启用'):'未知')}${fact('基础优先级',data.configuration?String(data.configuration.priority ?? 0):'未知')}${fact('原生协议',(data.protocols||[]).map(p=>protocolNames[p]||p).join('、')||'未发布')}${fact('上下文上限',effective.limit?.context)}${fact('输出上限',effective.limit?.output)}${fact('目录状态',catalogState)}${fact('目录来源',meta.source)}${fact('目录修订',meta.metadata_revision)}${fact('目录引用',meta.catalog_reference)}</div>`+
      `<h3 class="subheading">推理能力（有效值）</h3><div class="detail-facts">${fact('推理支持',reasoning===true?'声明支持':reasoning===false?'声明不支持':'未声明')}${fact('推理声明来源',layer('reasoning'))}${fact('推理档位来源',layer('reasoning_options'))}${fact('effort 档位声明',efforts.join('、')||'无')}</div>`+
      (reasoning===false?notice('模型显式声明关闭推理（reasoning 为 false）。即使存在档位声明，也不会投影到编程工具。','warning'):'')+
      (options.length?options.map(o=>`<div class="list-row"><div class="grow"><strong>${escapeHtml(o?.type||'未声明类型')}</strong><small class="label-note mono">${escapeHtml((Array.isArray(o?.values)?o.values:[]).join('、')||'未列出值')}</small>${o?.type==='effort'?'<p class="muted">effort 值声明工具可选择的推理档位，不是默认档位。</p>':''}</div></div>`).join(''):'<p class="muted">未声明推理档位（reasoning options 缺失）；不会合成或推断档位。</p>')+
      notice('来源区分：手动覆盖优先于目录合并；“未声明”表示该层没有此字段，不代表能力为否。')+
      `<h3 class="subheading">各编程工具的期望能力映射</h3>`+
      (matrix.length?matrix.map(({name,projection})=>`<div class="list-row"><div class="grow"><strong>${escapeHtml(name)}</strong>${projectionBlock(projection)}</div></div>`).join(''):notice('此次模型检查未提供各工具的期望档位映射。','warning'))+
      notice('以上是按模型能力声明生成的通用能力映射。将模型加入工具配置后，可在“编程工具”的配置详情中查看针对具体配置的映射与应用影响。')+
      `<div class="actions">${button('打开工具配置','navigate','agents','soft')}</div>`+
      detail(data,'查看检查结果与原始信息');
  }catch(error){if(generation===state.dialogGeneration)$('dialog-content').innerHTML=notice(escapeHtml(error.message),'error');}
}
async function agentDetail(target) {
  const generation=openDialog(target,'<div class="loading">正在检查工具配置…</div>','CODING TOOL');
  try {const data=await read('agent inspect',[target]);if(generation!==state.dialogGeneration)return;
    const config=state.config.agents[target];
    $('dialog-content').innerHTML=notice('模型选择只保存设置。点击“应用到工具”才会写入实际配置。')+`<div class="detail-facts">${fact('应用状态',stateLabel(data.applied_state))}${fact('默认模型',defaultLabel(config.default,config.agent))}${fact('工具当前默认',nativeDefaultLabel(data.native_default))}</div><div class="actions">${button('添加模型来源','agent-source',target,'','plus')}${button(config.agent==='codex'?'选择默认模型':'更改默认模型（可选）','agent-default',target,'soft')}</div><h3 class="subheading">模型来源</h3>${Object.entries(config.providers).map(([name,p])=>`<div class="list-row"><strong>${escapeHtml(name)}</strong><small class="label-note">${escapeHtml(p.provider==='tmax'?'tmax 本地网关':providerName(p.provider))} · ${p.models.length} 个模型</small><div class="actions">${button('添加可选模型','agent-model',JSON.stringify([target,name]),'small')}</div></div>`).join('') || '<p class="muted">尚未配置来源。</p>'}${nativeProjectionSection(data)}${blockersSection(data.blockers)}<h3 class="subheading">应用与恢复</h3><div class="actions">${button('应用到工具','agent-apply',target,'primary')}${button('恢复到应用前','agent-restore',target)}${button('更多配置','agent-advanced',target,'small')}</div>${detail(data,'查看检查结果、阻塞原因与受影响文件')}`;
  }catch(error){if(generation===state.dialogGeneration)$('dialog-content').innerHTML=notice(escapeHtml(error.message),'error');}
}
function agentSource(target) {
  const gatewayOption=state.config.gateway?[['@gateway','tmax 本地网关']]:[];
  const entries=state.config?.model_aliases || [];
  const gatewayHint=!state.config.gateway?notice('通过网关使用之前，需要先创建网关入口并配置/启动网关。'+`<div class="actions">${button('去模型页创建入口','navigate','models','small')}${button('配置网关','gateway-configure','','small soft')}</div>`):entries.length?'':notice('网关已配置，但还没有工具可选的入口。'+`<div class="actions">${button('去模型页创建入口','navigate','models','small')}</div>`);
  formDialog('添加模型来源','选择工具直接连接的接入，或通过 tmax 网关连接。',field('name','工具内的来源名称','',{required:true,placeholder:'例如：deepseek'})+field('source','连接来源','',{required:true,options:[['','请选择'],...Object.keys(state.config.providers).filter(p=>p!=='tmax').map(p=>[p,providerName(p)]),...gatewayOption]})+gatewayHint,()=>({operation:'agent provider add',operands:[target,value('name').trim()],args:{provider:[value('source')==='@gateway'?'tmax':value('source')]}}));
}
function agentModel(encoded) {
  const [target,name]=JSON.parse(encoded);const source=state.config.agents[target].providers[name];
  const relayed=source.provider==='tmax';
  if(relayed && !(state.models || []).some(model=>model.kind==='alias' && model.enabled && (model.published_protocols || []).length)) {
    openDialog('先创建网关入口',empty('这个工具来源还没有可选的网关入口','编程工具只选择网关入口，不直接选择原始模型编号。先去模型页给模型起一个名字。',button('去创建网关入口','navigate','models','primary','plus'),'models'),'CODING TOOL');
    return;
  }
  const candidates=Object.keys(protocolNames).flatMap(p=>(state.models || []).filter(m=>{
    if(!m.enabled || !m.published_protocols?.includes(p)) return false;
    if(relayed) return m.kind==='alias';
    return m.kind==='concrete' && m.id.startsWith(source.provider+'/');
  }).map(m=>[JSON.stringify([relayed?m.id:m.id.slice(source.provider.length+1),p]),`${m.id} · ${protocolNames[p]}`]));
  formDialog('添加可选模型',state.config.agents[target].agent==='codex'?'添加到此来源的模型列表后，可选择为默认模型。':'应用后可在工具中选择这些模型，保留当前默认模型。',field('model','模型与原生协议','',{required:true,options:[['','请选择'],...candidates],help:'仅列出上游已声明的协议，Responses 优先。选择后由工具使用该协议请求；网关不转换协议，已有设置不会自动更改。'}),()=>{const [id,protocol]=JSON.parse(value('model'));return {operation:'agent model add',operands:[target,name,id],args:{protocol:[protocol]}};});
}
function defaultEffortLabel(defaultRef) {
  return defaultRef?.effort || defaultRef?.native_effort || '';
}
function defaultLabel(defaultRef, agent) {
  if (!defaultRef) return agent === 'codex' ? '尚未选择' : '沿用工具当前选择';
  const effort = defaultEffortLabel(defaultRef);
  return defaultRef.id + (effort ? ' · ' + effort : '');
}
function nativeDefaultLabel(native) {
  if (!native || native.state !== 'available') return '无法读取';
  const fields = native.fields || {};
  if (fields.present === false) return '工具未配置';
  const parts = [fields.provider, fields.model, fields.effort].filter(Boolean);
  return parts.length ? parts.join(' · ') : '未读取';
}
async function agentDefault(target) {
  const config = state.config.agents[target];
  const agent = config.agent;
  const projected = ['dsh','pi','omp','opencode'].includes(agent);
  let inspect = null;
  try { inspect = await read('agent inspect',[target]); } catch { inspect = null; }
  const efforts = new Map();
  for (const entry of inspect?.native_projection || []) {
    for (const model of entry.models || []) {
      efforts.set(JSON.stringify([entry.name,model.id,model.protocol]), Array.isArray(model.efforts) ? model.efforts : []);
    }
  }
  const effortsFor = key => key && key !== '@native' ? (efforts.get(key) || []) : [];
  const effortOptions = key => {
    const list = effortsFor(key);
    const options = [['','沿用工具当前强度'], ...list.map(effort => [effort, effort])];
    if (key === selected && currentEffort && !list.includes(currentEffort)) {
      options.push([currentEffort, `${currentEffort}（当前配置）`]);
    }
    return options;
  };
  const choices = Object.entries(config.providers).flatMap(([name,p]) => p.models.map(m => [JSON.stringify([name,m.id,m.protocol]), `${name} / ${m.id} · ${protocolNames[m.protocol] || m.protocol}`]));
  const selected = config.default ? JSON.stringify([config.default.provider,config.default.id,config.default.protocol]) : (agent === 'codex' ? '' : '@native');
  const configuredKey = config.default ? selected : null;
  const currentEffort = defaultEffortLabel(config.default);
  const effortField = projected
    ? field('effort','推理强度',currentEffort,{options: effortOptions(selected),help:'可选值来自该模型在工具中可表示的档位。不选择则保留工具当前值；tmax 不会写未配置的字段。'})
    : field('native-effort','原生推理档位',currentEffort,{help:'Codex/Hermes 没有可校验的选择器；tmax 按原生值原样写入。留空则保留工具当前值。'});
  formDialog('默认模型与推理强度',(agent==='opencode'?'OpenCode 的默认模型与 variant 是同一个原生字段；不配置强度时 tmax 会保留同模型现有 variant，更换模型会替换整个默认引用。':'')+'默认选择按字段管理：只写显式配置的字段，未配置的强度保留工具当前值。保存后，点击“应用到工具”才会写入。',field('selection','默认模型',selected,{required:true,options:[...(agent==='codex'?[['','请选择']]:[['@native','沿用工具原有默认模型']]),...choices]})+effortField,()=>{
    if(value('selection')==='@native')return {operation:'agent default clear',operands:[target]};
    const [name,id,protocol]=JSON.parse(value('selection'));
    const args={protocol:[protocol]};
    if(projected){if(value('effort'))args.effort=[value('effort')];}
    else if(value('native-effort'))args['native-effort']=[value('native-effort')];
    return {operation:'agent default set',operands:[target,name,id],args};
  });
  const selection=$('f-selection'), effort=$('f-effort');
  if(selection && effort){
    const update=()=>{
      const list=effortsFor(selection.value);
      const keep=effort.value;
      let chosen=keep;
      let options='<option value="">沿用工具当前强度</option>'+list.map(item=>`<option value="${escapeHtml(item)}">${escapeHtml(item)}</option>`).join('');
      if(!list.includes(chosen)){
        if(selection.value===configuredKey && currentEffort && !list.includes(currentEffort)){
          options+=`<option value="${escapeHtml(currentEffort)}">${escapeHtml(currentEffort)}（当前配置）</option>`;
          chosen=currentEffort;
        } else chosen='';
      }
      effort.innerHTML=options;
      effort.value=chosen;
    };
    selection.addEventListener('change',update);
  }
}
function configureGateway(afterSave) {
  formDialog('网关设置','设置本地监听地址。首次配置会生成共享密钥；保存不会自动启动网关。',field('listen','监听地址',state.config.gateway?.listen || '127.0.0.1:8317',{required:true,help:'仅用于本机连接，例如 127.0.0.1:8317。'}),()=>({operation:'gateway configure',args:{listen:[value('listen').trim()]}}),{stayOpen:true,onSaved:afterSave?async()=>{await afterSave();}:undefined});
}
function startGateway(afterSave) {
  formDialog('启动网关','启动本地网关；新进程由系统托管，确认就绪后才报告成功。不会修改工具配置。','',()=>({operation:'gateway start'}),{submit:'启动网关',stayOpen:true,onSaved:afterSave?async()=>{await afterSave();}:undefined});
}

async function gatewayEntrySetup(encoded) {
  const [name,modelId]=JSON.parse(encoded);
  const gateway=gatewayStatus();
  if(!gateway.configured) configureGateway(()=>gatewayEntryStatus(name,modelId));
  else if(!gateway.known) { await refresh(); gatewayEntryStatus(name,modelId); }
  else if(!gateway.running) startGateway(()=>gatewayEntryStatus(name,modelId));
  else if(!gateway.ready) { await refresh(); gatewayEntryStatus(name,modelId); }
  else gatewayEntryStatus(name,modelId);
}

const operandLabels={'Provider ID':'接入 ID','Qualified model':'具体模型引用','Alias ID':'网关入口名','Target ID':'工具配置名称','Native provider entry':'工具内来源名称','Model ID':'模型 ID','Catalog provider ID':'目录提供商 ID','Request handle':'请求记录标识','Recovery handle':'恢复记录标识','Native role':'原生模型角色'};
const operationLabels={'gateway start':'启动网关','gateway stop':'停止网关','gateway restart':'重启网关','agent apply':'应用到工具','agent restore':'恢复到应用前','provider remove':'移除接入','model remove':'移除模型','model alias remove':'移除网关入口','provider refresh':'查询上游信息','provider login':'登录接入','model explain':'查看模型选择依据','agent discover':'发现本地安装','skill install':'安装 tmax 使用技能'};
const operationEffects={
  'skill install':'将 tmax 使用说明安装到本机技能目录，供编程工具读取。可先预览目标路径；不会修改模型配置。',
  'gateway start':'启动本地网关；新进程由系统托管，确认就绪后才报告成功。不会启用登录自启动。',
  'gateway stop':'停止推理并取消进行中的请求，不会重放；管理页面继续运行，自动恢复不会重新打开已停止的推理。',
  'gateway restart':'更换网关进程并取消进行中的请求。页面会重新连接，确认新进程就绪后才报告完成。',
  'agent apply':'将已保存的模型选择写入此工具的实际配置。可先预览涉及的文件与影响；写入会覆盖 tmax 管理的字段，未管理字段保留。',
  'agent restore':'恢复最近一次成功应用前的 tmax 管理快照；未管理字段保留，之后对已管理字段的修改会被覆盖。',
  'provider remove':'移除此接入的已保存设置。若仍被引用，操作会被拒绝；不会注销上游账户。',
  'model remove':'移除模型登记；被工具或别名引用时，需先解除相关引用。',
  'model alias remove':'移除此模型别名，不改变其他模型或工具的直接连接。',
  'provider refresh':'这是一次主动的上游查询，可能访问上游提供商。不会自动登记新模型或执行推理。',
  'model probe':'这会向上游发送真实推理请求，可能消耗额度或产生费用。仅在明确需要时执行。',
  'web stop':'停止管理页面后，浏览器将无法继续连接。需要通过命令行重新打开。',
};
function argumentControl(name, meta) {
  const node=document.createElement('div');node.className='argument-group';node.dataset.argument=name;node.dataset.switch=String(!!meta.switch);
  const title=document.createElement('strong');title.textContent='--'+name;node.append(title);
  const rows=document.createElement('div');node.append(rows);
  function addRow(initial=[]) {
    const row=document.createElement('div');row.className='argument-row';row.dataset.row='true';
    for(let part=0;part<(meta.arity || 1);part++) {
      const choices=part===0?(meta.fields?.length?meta.fields:meta.choices || []):[];
      const label=document.createElement('label');label.className='field';
      const span=document.createElement('span');span.textContent=meta.arity===2?(part===0?(name==='endpoint'?'原生协议':'字段'):'值（可以为空字符串）'):'值';label.append(span);
      const input=document.createElement(choices.length?'select':'input');input.dataset.part=String(part);input.autocomplete='off';
      if(choices.length)for(const choice of ['',...choices]){const option=document.createElement('option');option.value=choice;option.textContent=choice || '不设置';input.append(option);}
      if(meta.switch)input.type='checkbox';
      if(initial[part]!==undefined){if(meta.switch)input.checked=initial[part]==='true';else input.value=initial[part];}
      label.append(input);row.append(label);
    }
    if(meta.repeatable){const remove=document.createElement('button');remove.type='button';remove.className='btn small';remove.textContent='移除';remove.addEventListener('click',()=>row.remove());row.append(remove);}
    rows.append(row);
  }
  addRow();
  if(meta.repeatable){const add=document.createElement('button');add.type='button';add.className='btn small';add.textContent='添加一项';add.addEventListener('click',()=>addRow());node.append(add);}
  return node;
}
function collectArguments() {
  const args={};
  for(const group of document.querySelectorAll('#operation-arguments [data-argument]')) {
    const values=[];
    for(const row of group.querySelectorAll('[data-row]')) {
      const inputs=[...row.querySelectorAll('[data-part]')];
      if(group.dataset.switch==='true'){if(inputs[0].checked)values.push('true');continue;}
      if(inputs.every(input=>input.value===''))continue;
      // Empty second operands are valid string values, not an omitted --set pair.
      if(inputs.length===2 && !inputs[0].value)throw Error('请选择字段或协议，再填写对应值。');
      values.push(...inputs.map(input=>input.value));
    }
    if(values.length)args[group.dataset.argument]=values;
  }
  return args;
}
function openOperation(operation, operands=[], args={}) {
  if(operation==='provider login' && state.config.providers[operands[0]]?.integration==='codex-subscription'){codexLogin(operands[0]);return;}
  const entry=state.catalog.find(c=>c.operation===operation);
  if(!entry){toast('此版本未提供该操作，请查看高级操作列表。');return;}
  const fields=Array.from({length:entry.operands.max},(_,i)=>field('operand-'+i,operandLabels[entry.operands.labels[i]] || entry.operands.labels[i] || `参数 ${i+1}`,operands[i] || '',{required:i<entry.operands.min})).join('');
  const protectedFields=operation==='provider key set'?field('key','接入 API Key','',{type:'password',help:'提交或关闭后清空，不保存在浏览器。'}):'';
  const revisionField=entry.revision_guard?field('revision','配置版本保护',state.revision || '',{help:'默认为本次读取的配置版本，阻止覆盖其他操作的新修改。'}):'';
  formDialog(operationLabels[operation] || '高级操作',operationEffects[operation] || (entry.mutation?'填写参数后可预览影响，再执行操作。参数与命令行一致。':'读取本地信息，不自动请求上游服务。'),
    `<p class="form-intro mono">${escapeHtml(operation)}</p>${fields}<div id="operation-arguments"></div>${protectedFields}<details><summary>版本保护</summary>${revisionField || '此操作不修改配置文件，无需版本保护。'}</details>`,()=>{
      const operands=Array.from({length:entry.operands.max},(_,i)=>value('operand-'+i));while(operands.length && !operands[operands.length-1])operands.pop();
      return {operation,operands,args:collectArguments(),options:{key:value('key'),revision:entry.revision_guard?value('revision') || null:null}};
    },{preview:entry.mutation,stayOpen:true,submit:entry.mutation?'执行操作':'读取信息',eyebrow:'ADVANCED OPERATION'});
  for(const arg of entry.arguments) {
    if(/-(fd|stdin)$/.test(arg)||arg==='non-interactive')continue;
    const meta=entry.argument_metadata?.[arg] || {arity:1};const group=argumentControl(arg,meta);$('operation-arguments').append(group);
    if(args[arg]) {
      const arity=meta.arity || 1;
      for(let n=0;n<args[arg].length;n+=arity){if(n && meta.repeatable)group.querySelector(':scope > button').click();const row=[...group.querySelectorAll('[data-row]')].at(-1);row.querySelectorAll('[data-part]').forEach((input,i)=>{if(meta.switch)input.checked=args[arg][n+i]==='true';else input.value=args[arg][n+i] ?? '';});}
    }
  }
}
function advanced(group='') {
  const entries=state.catalog.filter(c=>c.operation!=='gateway key show'&&(!group||c.command[0]===group));
  openDialog('高级操作',`<p class="form-intro">选择操作后填写参数。可按命令名称搜索。</p>${field('command','查找操作','',{placeholder:'搜索命令，例如 model rule'})}<div id="command-list"></div>`,'ALL OPERATIONS');
  const show=()=>{const matches=entries.filter(c=>c.operation.includes(value('command').toLowerCase()));$('command-list').innerHTML=matches.map(c=>`<div class="list-row split"><div><h3 class="mono">${escapeHtml(c.operation)}</h3><small>${c.mutation?'修改配置或运行状态 · 支持预览':'本地只读'}</small></div>${button('打开','operation',c.operation,'small')}</div>`).join('') || '<p class="muted">没有匹配的操作。</p>';};
  $('f-command').addEventListener('input',show);show();
}
async function history() {
  const generation=state.generation;const container=$('history-panel');if(!container)return;
  container.innerHTML='<div class="loading">正在读取本地请求记录…</div>';
  try {const data=await read('history list');if(state.area!=='gateway'||generation!==state.generation||container!==$('history-panel'))return;
    container.innerHTML=data.records?.length?`<div class="panel-body"><h3 class="subheading">${data.records.length} 条保留记录</h3>${notice('仅包含当前进程保留的网关请求，不代表上游账单或全部账户用量。')}${data.records.map(record=>detail(record,'查看请求 '+(record.request || '详情'))).join('')}${detail(data.coverage,'查看记录覆盖范围与保留限制')}</div>`:empty('还没有网关请求','当前进程没有保留的请求记录。直接连接流量不会出现在这里。','','history',true);
  }catch(error){if(container===$('history-panel'))container.innerHTML=notice(escapeHtml(error.message),'error');}
}
async function revealKey() {
  clearReveal();
  const generation=revealGeneration;
  try {const response=await http('/api/gateway-key/reveal',{});if(state.area!=='gateway'||generation!==revealGeneration)return;
    if(!response.key)throw Error(response.error?.message || '共享密钥暂不可用，请检查网关配置与密钥状态。');
    $('revealed').textContent=response.key;$('revealed').hidden=false;
  }catch(error){if(generation===revealGeneration)toast(error.message);}
}
async function dispatch(action,id) {
  if(state.busy){toast('正在处理当前操作，请稍候。');return;}
  switch(action) {
    case 'retry': await initialize();break;
    case 'refresh-page': await refresh();break;
    case 'navigate': location.hash=id;break;
    case 'close': $('dialog').close();break;
    case 'provider-add': await addProvider();break;
    case 'provider-detail': await providerDetail(id);break;
    case 'provider-edit': editProvider(id);break;
    case 'provider-failure-policy': providerFailurePolicy(id);break;
    case 'provider-failure-reset': formDialog('重置接入错误状态',`清除 ${escapeHtml(id)} 的连续错误计数和生效中的固定优先级。不会删除策略，也不会验证上游已经恢复。`,notice('请先预览影响；确认重置后，后续请求重新累计错误。'),()=>({operation:'provider failure-reset',operands:[id]}),{submit:'重置错误状态',success:'错误状态已重置',onSaved:()=>providerDetail(id)});break;
    case 'provider-quota-resume': formDialog('手动恢复额度路由',`清除 ${escapeHtml(id)} 的自动额度暂停状态。不会检查上游额度，也不会启用已停用的接入。`,notice('请先预览影响；新的确认额度拒绝仍会再次暂停此接入。','warning'),()=>({operation:'provider quota-resume',operands:[id]}),{submit:'恢复额度路由',success:'额度暂停状态已清除',onSaved:()=>providerDetail(id)});break;
    case 'provider-auth': providerAuth(id);break;
    case 'provider-remove': openOperation('provider remove',[id]);break;
    case 'provider-advanced': openOperation('provider update',[id]);break;
    case 'provider-quota': await providerQuota(id);break;
    case 'provider-quota-all': await refreshAllQuotas();break;
    case 'provider-input': openOperation('provider input add',[id]);break;
    case 'model-add': modelForm('',id);break;
    case 'model-edit': modelForm(id);break;
    case 'model-detail': await modelDetail(id);break;
    case 'model-advanced': openOperation('model update',[id]);break;
    case 'model-inherit': openOperation('model update',[id],{clear:['overrides.name']});break;
    case 'model-remove': openOperation('model remove',[id]);break;
    case 'model-tab': state.modelKind=id;state.query='';render();break;
    case 'alias-add': aliasForm();break;
    case 'alias-edit': aliasForm(id);break;
    case 'alias-detail': {const [name]=JSON.parse(id);await modelDetail(name,aliasProtocol(name));break;}
    case 'alias-remove': {const [name]=JSON.parse(id);openOperation('model alias remove',[name],{});break;}
    case 'alias-explain': {const [name]=JSON.parse(id);const protocol=aliasProtocol(name);openOperation('model explain',[name],protocol?{protocol:[protocol]}:{});break;}
    case 'agent-add': agentForm(id);break;
    case 'agent-discover': agentForm(id);break;
    case 'agent-detail': await agentDetail(id);break;
    case 'agent-source': agentSource(id);break;
    case 'agent-model': agentModel(id);break;
    case 'agent-default': agentDefault(id);break;
    case 'agent-apply': formDialog('应用到工具',`将模型配置写入 ${escapeHtml(id)}。完成后重新打开工具即可使用。`,'',()=>({operation:'agent apply',operands:[id]}),{submit:'应用配置',stayOpen:true});break;
    case 'agent-restore': openOperation('agent restore',[id]);break;
        case 'agent-advanced': openOperation('agent inspect',[id]);break;
    case 'gateway-configure': configureGateway();break;
    case 'gateway-start': startGateway();break;
    case 'gateway-entry-add': gatewayEntryForm(id);break;
    case 'gateway-entry-manage': gatewayEntryManage(id);break;
    case 'gateway-entry-status': {const [name,modelId]=JSON.parse(id);gatewayEntryStatus(name,modelId);break;}
    case 'gateway-entry-setup': gatewayEntrySetup(id);break;
    case 'gateway-entry-refresh': { const [name,modelId]=JSON.parse(id); await refresh(); await gatewayEntryStatus(name,modelId); break; }
    case 'autostart': formDialog('登录时启动','登录时启动默认开启：下次登录会按已保存配置自动启动网关。关闭后下次登录不再自动启动；当前运行中的网关不受影响。',field('enabled','登录时启动',String(state.runtime?.autostart?.saved_intent ?? true),{options:[['false','关闭'],['true','启用']]}),()=>({operation:'gateway configure',args:{set:['autostart',value('enabled')]}}),{stayOpen:true});break;
    case 'reveal': await revealKey();break;
    case 'hide-key': clearReveal();break;
    case 'history': await history();break;
    case 'usage-period': state.usagePeriod=id;state.usageError=null;state.usage=null;usageInvalidateReads();renderUsage();await usageRead();break;
    case 'usage-read': await usageRead();break;
    case 'usage-breakdown': await usageBreakdownRead(id);break;
    case 'usage-insights': await usageInsightsRead();break;
    case 'advanced': advanced(id);break;
    case 'operation': openOperation(id);break;
    case 'copy': try {await navigator.clipboard.writeText(id);toast('地址已复制');}catch(_){toast('无法自动复制，请选择地址后手动复制。');}break;
  }
}
document.addEventListener('click',event=>{if(state.busy && event.target.closest('a[data-area],a.brand')){event.preventDefault();toast('正在处理当前操作，请稍候。');return;}const target=event.target.closest('[data-action]');if(target)dispatch(target.dataset.action,target.dataset.id || '').catch(error=>toast(error.message));});
$('dialog-close').addEventListener('click',()=>{if(!state.busy)$('dialog').close();});
$('dialog').addEventListener('cancel',event=>{if(state.busy)event.preventDefault();});
$('dialog').addEventListener('close',()=>{stopLoginPolling();state.dialogGeneration++;$('dialog-content').querySelectorAll('input[type=password]').forEach(i=>{i.value='';});$('dialog-content').replaceChildren();});
$('refresh').innerHTML=icon('refresh');$('advanced-icon').innerHTML=icon('settings');
$('refresh').addEventListener('click',()=>{if(!state.busy)refresh();});
$('advanced').addEventListener('click',()=>{if(!state.busy)advanced();});
window.addEventListener('hashchange',()=>navigate(location.hash.slice(1)));
window.addEventListener('pagehide',()=>{stopLoginPolling();clearReveal();document.querySelectorAll('input[type=password]').forEach(i=>{i.value='';});});
document.addEventListener('visibilitychange',()=>{if(document.hidden)clearReveal();});
async function initialize() {
  $('navigation').innerHTML=Object.entries(areas).map(([key,[title]])=>`<a href="#${key}" class="nav-item" data-area="${key}">${icon(key)}${title}</a>`).join('');
  navigate(location.hash.slice(1));
  try {state.catalog=await http('/api/catalog');if(!Array.isArray(state.catalog))throw Error('操作列表格式不可识别。');await refresh();}
  catch(error){$('content').setAttribute('aria-busy','false');$('content').innerHTML=empty('暂时无法连接工作台',escapeHtml(error.message),button('重试','retry'),'info');$('connection').textContent='连接不可用';}
}
initialize();
