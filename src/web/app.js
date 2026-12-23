'use strict';

/* ---------- 基础 ---------- */

const $ = (sel) => document.querySelector(sel);
/** 浏览器本地存登录令牌用的键。 */
const TOKEN = 'todo-notify-token';
/** 当前登录的人：{ id, name, admin }。 */
let me;
/** 服务端信息：{ tz, now, public_url, channels }，登录后取。 */
let meta;

/** 建元素：tag 可带 `.class`；props 里 on* 绑事件，元素本身有的属性直接赋值，其余设为 attribute。 */
function h(tag, props = {}, ...children) {
  const [name, ...classes] = tag.split('.');
  const el = document.createElement(name);
  if (classes.length) el.className = classes.join(' ');
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k in el) el[k] = v;
    else el.setAttribute(k, v);
  }
  el.append(...children.flat().filter((c) => c != null && c !== false && c !== ''));
  return el;
}

async function api(method, path, body) {
  const headers = {};
  const token = localStorage.getItem(TOKEN);
  if (token) headers.Authorization = `Bearer ${token}`;
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  // 相对路径：挂在反代的子路径下也能用
  const res = await fetch(`api${path}`, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  if (res.status === 401) {
    localStorage.removeItem(TOKEN);
    showLogin();
    throw new Error('登录已失效，请重新登录');
  }
  const text = await res.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    // axum 解析请求体失败时回的是纯文本
  }
  if (!res.ok) throw new Error(data?.message ?? (text || res.statusText));
  return data;
}

function toast(message, error = false) {
  const el = $('#toast');
  el.textContent = message;
  el.className = error ? 'show error' : 'show';
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (el.className = ''), 3000);
}

/** 执行操作，出错弹提示；回是否成功。 */
async function run(fn, done) {
  try {
    await fn();
    if (done) toast(done);
    return true;
  } catch (e) {
    toast(e.message, true);
    return false;
  }
}

/** 接口给的时间已按服务端时区（如 `2026-11-28T09:30:00+08:00`），截成 `YYYY-MM-DD HH:MM` 显示。 */
const fmt = (t) => (t == null ? '—' : t.slice(0, 16).replace('T', ' '));
/** 服务端时区的今天：本机时钟加上服务端的时差（meta.now 末尾的 `+08:00`）。 */
function today() {
  const [, sign, hh, mm] = meta.now.match(/([+-])(\d\d):(\d\d)$/);
  const offset = (sign === '-' ? -1 : 1) * (hh * 60 + +mm);
  return new Date(Date.now() + offset * 60000).toISOString().slice(0, 10);
}
const pad = (n) => String(n).padStart(2, '0');
const daysIn = (year, month) => new Date(Date.UTC(year, month, 0)).getUTCDate();

const field = (label, ...content) => h('div.field', {}, h('span.label', {}, label), ...content);
const hint = (text) => h('small.muted', {}, text);
const empty = (text) => h('p.empty', {}, text);
const page = (actions, body) => h('section', {}, h('div.toolbar', {}, actions), body);
const table = (heads, rows) =>
  h('table', {}, h('thead', {}, h('tr', {}, heads.map((x) => h('th', {}, x)))), h('tbody', {}, rows));
const select = (options, value, onchange) =>
  h('select', { onchange: (e) => onchange(e.target.value) },
    Object.entries(options).map(([k, v]) => h('option', { value: k, selected: k === value }, v)));
/** 选渠道的勾选框，勾了哪些写进 chosen（渠道 id 的 Set）。 */
const channelChecks = (channels, chosen) =>
  channels.length
    ? h('div.checks', {}, channels.map((ch) =>
        h('label.check', {},
          h('input', { type: 'checkbox', checked: chosen.has(ch.id), onchange: (e) => (e.target.checked ? chosen.add(ch.id) : chosen.delete(ch.id)) }),
          ch.name)))
    : hint('还没有渠道，先到「渠道」页添加');

/** 打开编辑弹窗；save 成功后关闭并刷新当前页。 */
function dialog(title, fields, save, extra = []) {
  const dlg = $('#editor');
  const submit = async (e) => {
    e.preventDefault();
    if (await run(save, '已保存')) {
      dlg.close();
      render();
    }
  };
  dlg.replaceChildren(
    h('form', { onsubmit: submit },
      h('h2', {}, title),
      fields,
      h('div.buttons', {},
        extra,
        h('span.spacer'),
        h('button', { type: 'button', onclick: () => dlg.close() }, '取消'),
        h('button.primary', {}, '保存'))));
  dlg.showModal();
}

/* ---------- 提醒规则 ---------- */

const WEEK = ['一', '二', '三', '四', '五', '六', '日'];
const KINDS = { cycle: '周期循环', once: '日程', monthly: '每月', yearly: '每年', weekly: '每周', daily: '每天' };
const FILTERS = { all: '不限', workday: '仅工作日', restday: '仅休息日', holiday: '仅法定节假日' };

/** [1, 2, 3, 5] → "1-3, 5" */
function ranges(nums) {
  const out = [];
  for (let i = 0; i < nums.length; ) {
    let j = i;
    while (j + 1 < nums.length && nums[j + 1] === nums[j] + 1) j++;
    out.push(j > i ? `${nums[i]}-${nums[j]}` : `${nums[i]}`);
    i = j + 1;
  }
  return out.join(', ');
}

/** "1-19, 23-25" → [1, …, 19, 23, 24, 25]；范围是否越界交给服务端判断。 */
function parseRanges(text) {
  const out = new Set();
  for (const part of text.split(/[\s,，、]+/).filter(Boolean)) {
    const m = /^(\d+)(?:-(\d+))?$/.exec(part);
    if (!m) throw new Error(`看不懂「${part}」，请写成 1, 2, 5 或 1-19, 23-25`);
    const [from, to] = [+m[1], +(m[2] ?? m[1])];
    if (to - from > 3650) throw new Error(`「${part}」范围太大`);
    for (let n = from; n <= to; n++) out.add(n);
  }
  return [...out];
}

const monthDay = (key) => `${+key.slice(0, 2)} 月 ${+key.slice(3)} 日`;

function describe({ dates: d, times, filter }) {
  const days = {
    cycle: () => `${d.length} 天一周期（${d.start} 起）第 ${ranges(d.days)} 天`,
    once: () => (d.dates.length > 3 ? `${d.dates.slice(0, 3).join('、')} 等 ${d.dates.length} 天` : d.dates.join('、')),
    monthly: () => `每月 ${ranges(d.days)} 号`,
    yearly: () => `每年 ${d.days.map(([m, day]) => `${m} 月 ${day} 日`).join('、')}`,
    weekly: () => `每周${d.days.map((n) => WEEK[n - 1]).join('、')}`,
    daily: () => '每天',
  }[d.kind]();
  const only = filter === 'all' ? '' : `（${FILTERS[filter]}）`;
  return `${days}${only} ${times.map((t) => t.slice(0, 5)).join('、')}`;
}

function ackText(ack) {
  if (!ack) return '不需要';
  const times = ack.limit ? `最多 ${ack.limit} 次` : '直到确认';
  return `每 ${ack.interval} 分钟重发，${times}`;
}

/* ---------- 任务 ---------- */

async function tasksView() {
  const [tasks, channels] = await Promise.all([api('GET', '/tasks'), api('GET', '/channels')]);
  const names = Object.fromEntries(channels.map((c) => [c.id, c.name]));
  const toggle = (t) =>
    run(() => api('PUT', `/tasks/${t.id}`, { config: t.config, enabled: !t.enabled }), t.enabled ? '已停用' : '已启用').then(render);
  const remove = (t) =>
    confirm(`删除任务「${t.config.name}」和它的提醒记录？`) && run(() => api('DELETE', `/tasks/${t.id}`), '已删除').then(render);
  const test = (t) => run(() => api('POST', `/tasks/${t.id}/test`), '测试通知已发出');
  const rows = tasks.map((t) =>
    h('tr', { className: t.enabled ? '' : 'off' },
      h('td', {}, h('div', {}, t.config.name), h('div.muted', {}, t.config.content)),
      h('td', {}, describe(t.config.schedule)),
      h('td', {}, t.config.channels.map((id) => names[id] ?? id).join('、')),
      h('td', {}, ackText(t.config.ack)),
      h('td', {}, t.enabled ? fmt(t.next_at) : '已停用'),
      h('td.actions', {},
        h('button', { onclick: () => test(t) }, '测试'),
        h('button', { onclick: () => taskEditor(t, channels) }, '编辑'),
        h('button', { onclick: () => toggle(t) }, t.enabled ? '停用' : '启用'),
        h('button.danger', { onclick: () => remove(t) }, '删除'))));
  return page(
    [h('button.primary', { onclick: () => taskEditor(null, channels) }, '新建任务')],
    tasks.length ? table(['任务', '规则', '渠道', '确认', '下次提醒', ''], rows) : empty('还没有任务'));
}

function taskEditor(task, channels) {
  const c = task?.config;
  const s = c?.schedule ?? { dates: { kind: 'daily' }, times: ['09:00'], filter: 'all' };
  const of = (kind) => (s.dates.kind === kind ? s.dates : {});
  // 每种方式各留一份草稿，来回切换不丢已选的内容
  const st = {
    kind: s.dates.kind,
    filter: s.filter,
    start: of('cycle').start ?? today(),
    length: of('cycle').length ?? 7,
    cycleDays: ranges(of('cycle').days ?? [1]),
    dates: new Set(of('once').dates),
    monthDays: new Set(of('monthly').days ?? [1]),
    yearDays: new Set((of('yearly').days ?? []).map(([m, d]) => `${pad(m)}-${pad(d)}`)),
    weekDays: new Set(of('weekly').days ?? [1, 2, 3, 4, 5]),
    times: new Set(s.times.map((t) => t.slice(0, 5))),
    month: ((of('once').dates ?? []).find((d) => d >= today()) ?? today()).slice(0, 7),
    yearMonth: 1,
  };

  const schedule = () => ({
    dates: {
      cycle: () => ({ kind: 'cycle', start: st.start, length: st.length, days: parseRanges(st.cycleDays) }),
      once: () => ({ kind: 'once', dates: [...st.dates] }),
      monthly: () => ({ kind: 'monthly', days: [...st.monthDays] }),
      yearly: () => ({ kind: 'yearly', days: [...st.yearDays].map((k) => k.split('-').map(Number)) }),
      weekly: () => ({ kind: 'weekly', days: [...st.weekDays] }),
      daily: () => ({ kind: 'daily' }),
    }[st.kind](),
    times: [...st.times],
    filter: st.filter,
  });

  const preview = h('p.preview.muted');
  let timer;
  const refreshPreview = () => {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        const next = await api('POST', '/tasks/preview', schedule());
        preview.className = 'preview muted';
        preview.textContent = next.length ? `接下来：${next.map(fmt).join('、')}` : '往后没有提醒';
      } catch (e) {
        preview.className = 'preview error';
        preview.textContent = e.message;
      }
    }, 300);
  };

  const flip = (set, key) => (set.has(key) ? set.delete(key) : set.add(key));
  /** 7 列格子，点一下切换选中；offset 为第一格前的空位。 */
  const grid = (count, set, { key = (n) => n, label = (n) => n, offset = 0, head } = {}) =>
    h('div.grid', {},
      head?.map((x) => h('span.head', {}, x)),
      Array.from({ length: offset }, () => h('span')),
      Array.from({ length: count }, (_, i) => {
        const k = key(i + 1);
        return h(set.has(k) ? 'button.day.on' : 'button.day', { type: 'button', onclick: () => (flip(set, k), update()) }, label(i + 1));
      }));
  const chips = (set, label = (k) => k) =>
    h('div.chips', {}, [...set].sort().map((k) =>
      h('span.chip', {}, label(k), h('button', { type: 'button', title: '移除', onclick: () => (set.delete(k), update()) }, '×'))));
  const monthBar = (title, shift) =>
    h('div.monthbar', {},
      h('button', { type: 'button', onclick: () => shift(-1) }, '‹'),
      h('strong', {}, title),
      h('button', { type: 'button', onclick: () => shift(1) }, '›'));
  const input = (props, onchange) =>
    h('input', { required: true, ...props, oninput: (e) => (onchange(e.target.value), refreshPreview()) });

  const datesBox = h('div.field');
  const renderDates = () =>
    datesBox.replaceChildren(...{
      cycle: () => [
        h('div.row', {},
          field('起始日期（第 1 天）', input({ type: 'date', value: st.start }, (v) => (st.start = v))),
          field('周期天数', input({ type: 'number', min: 1, max: 3650, value: st.length }, (v) => (st.length = +v)))),
        field('周期内第几天', input({ value: st.cycleDays, placeholder: '如 1, 2, 5 或 1-19, 23-25' }, (v) => (st.cycleDays = v))),
      ],
      once: () => {
        const [y, m] = st.month.split('-').map(Number);
        const shift = (n) => {
          st.month = new Date(Date.UTC(y, m - 1 + n, 1)).toISOString().slice(0, 7);
          renderDates();
        };
        const offset = (new Date(Date.UTC(y, m - 1, 1)).getUTCDay() + 6) % 7;
        return [
          monthBar(`${y} 年 ${m} 月`, shift),
          grid(daysIn(y, m), st.dates, { key: (n) => `${y}-${pad(m)}-${pad(n)}`, offset, head: WEEK }),
          chips(st.dates),
        ];
      },
      monthly: () => [grid(31, st.monthDays), hint('当月没有的日子（如 2 月 30、31 日）不提醒')],
      yearly: () => {
        const m = st.yearMonth;
        const shift = (n) => {
          st.yearMonth = ((m - 1 + n + 12) % 12) + 1;
          renderDates();
        };
        return [
          monthBar(`${m} 月`, shift),
          grid(daysIn(2000, m), st.yearDays, { key: (n) => `${pad(m)}-${pad(n)}` }),
          chips(st.yearDays, monthDay),
          hint('2 月 29 日只在闰年提醒'),
        ];
      },
      weekly: () => [grid(7, st.weekDays, { label: (n) => `周${WEEK[n - 1]}` })],
      daily: () => [],
    }[st.kind]());

  const timeInput = h('input', { type: 'time', value: '09:00' });
  const addTime = () => timeInput.value && (st.times.add(timeInput.value), update());
  const timesBox = h('div.field');
  const renderTimes = () =>
    timesBox.replaceChildren(chips(st.times), h('div.inline', {}, timeInput, h('button', { type: 'button', onclick: addTime }, '添加')));
  const update = () => {
    renderDates();
    renderTimes();
    refreshPreview();
  };

  const name = h('input', { value: c?.name ?? '', required: true, placeholder: '如：交房租' });
  const content = h('textarea', { value: c?.content ?? '', placeholder: '通知正文，可留空' });
  const chosen = new Set(c?.channels);
  const interval = h('input', { type: 'number', min: 1, value: c?.ack?.interval ?? 10, required: true });
  const limit = h('input', { type: 'number', min: 0, value: c?.ack?.limit ?? 3, required: true });
  // 禁用的 fieldset 里的输入框不参与表单校验，收起时不会挡住保存
  const ackBox = h('fieldset', { hidden: !c?.ack, disabled: !c?.ack },
    h('div.row', {}, field('每隔几分钟重发', interval), field('最多发几次（0 为不限）', limit)),
    hint(meta.public_url
      ? `通知里附确认链接（${meta.public_url}/ack/…），点开即可确认`
      : '没有设置 PUBLIC_URL，通知里不带确认链接，到「记录」页确认'));
  const ackOn = h('input', {
    type: 'checkbox',
    checked: !!c?.ack,
    onchange: () => (ackBox.hidden = ackBox.disabled = !ackOn.checked),
  });
  const enabled = h('input', { type: 'checkbox', checked: task?.enabled ?? true });

  const save = () => {
    const body = {
      config: {
        name: name.value,
        content: content.value,
        schedule: schedule(),
        channels: channels.filter((ch) => chosen.has(ch.id)).map((ch) => ch.id),
        ack: ackOn.checked ? { interval: +interval.value, limit: +limit.value } : null,
      },
      enabled: enabled.checked,
    };
    return task ? api('PUT', `/tasks/${task.id}`, body) : api('POST', '/tasks', body);
  };

  dialog(task ? '编辑任务' : '新建任务', [
    field('名称', name),
    field('正文', content),
    h('div.row', {},
      field('提醒方式', select(KINDS, st.kind, (v) => ((st.kind = v), update()))),
      field('日子筛选', select(FILTERS, st.filter, (v) => ((st.filter = v), refreshPreview())))),
    datesBox,
    field('当天几点', timesBox),
    preview,
    field('通知渠道', channelChecks(channels, chosen)),
    h('label.check', {}, ackOn, '需要确认：没确认就按间隔重发'),
    ackBox,
    h('label.check', {}, enabled, '启用'),
  ], save);
  update();
}

/* ---------- 即时通知 ---------- */

async function notifyView() {
  const channels = await api('GET', '/channels');
  const chosen = new Set();
  const title = h('input', { required: true });
  const content = h('textarea', { required: true });
  const button = h('button.primary', {}, '发送');
  // 失败原因留在页面上，好照着重发
  const failed = h('div.error');
  const send = async (e) => {
    e.preventDefault();
    button.disabled = true;
    try {
      await api('POST', '/channels/send', { channels: [...chosen], title: title.value, content: content.value });
      title.value = content.value = failed.textContent = '';
      toast('通知已发出');
    } catch (err) {
      failed.textContent = err.message;
    }
    button.disabled = false;
  };
  return page(
    [h('span.muted', {}, '马上发往选中的渠道，不记入提醒记录')],
    h('form.card', { onsubmit: send },
      field('通知渠道', channelChecks(channels, chosen)),
      field('标题', title),
      field('正文', content),
      h('div.buttons', {}, button),
      failed));
}

/* ---------- 渠道 ---------- */

/**
 * 各渠道的表单，type → { type, name, note, fields, style }：在服务端各渠道自己的文件里声明，登录后随 meta 取。
 * 每项有 key、label、type（text、multiline、headers、checkbox、number、select）、optional、placeholder、hint；
 * select 另有 options（[值, 显示名]，第一项为默认），number 另有 min、max。
 */
let CHANNELS;

const headersText = (headers = {}) => Object.entries(headers).map(([k, v]) => `${k}: ${v}`).join('\n');
const parseHeaders = (text) =>
  Object.fromEntries(text.split('\n').filter((l) => l.includes(':')).map((l) => {
    const i = l.indexOf(':');
    return [l.slice(0, i).trim(), l.slice(i + 1).trim()];
  }));

/** 没填的字段发什么：下拉框取第一项，其余见此表，文本为空串。 */
const BLANK = { checkbox: false, number: null, headers: {} };
const initial = (f) => (f.type === 'select' ? f.options[0][0] : Object.hasOwn(BLANK, f.type) ? BLANK[f.type] : '');

/** 渠道表单的一项，改动写回 values。 */
function channelInput(f, values) {
  const value = values[f.key] ?? initial(f);
  const set = (v) => (values[f.key] = v);
  if (f.type === 'checkbox') {
    return h('label.check', {}, h('input', { type: 'checkbox', checked: value, onchange: (e) => set(e.target.checked) }), f.label);
  }
  const props = { required: !f.optional, placeholder: f.placeholder };
  const text = (tag) => h(tag, { ...props, value, oninput: (e) => set(e.target.value.trim()) });
  const input = {
    select: () => select(Object.fromEntries(f.options), value, set),
    number: () =>
      h('input', {
        ...props,
        type: 'number',
        min: f.min,
        max: f.max,
        value: value ?? '',
        oninput: (e) => set(e.target.value === '' ? null : +e.target.value),
      }),
    headers: () => h('textarea', { ...props, value: headersText(value), oninput: (e) => set(parseHeaders(e.target.value)) }),
    multiline: () => text('textarea'),
  }[f.type] ?? (() => text('input'));
  return field(f.optional ? `${f.label}（可选）` : f.label, input(), f.hint && hint(f.hint));
}

async function channelsView() {
  const channels = await api('GET', '/channels');
  const remove = (ch) => confirm(`删除渠道「${ch.name}」？`) && run(() => api('DELETE', `/channels/${ch.id}`), '已删除').then(render);
  const rows = channels.map((ch) =>
    h('tr', {},
      h('td', {}, ch.name),
      h('td', {}, CHANNELS[ch.config.type].name),
      h('td.actions', {},
        h('button', { onclick: () => channelEditor(ch) }, '编辑'),
        h('button.danger', { onclick: () => remove(ch) }, '删除'))));
  return page(
    [h('button.primary', { onclick: () => channelEditor() }, '新建渠道')],
    channels.length ? table(['名称', '类型', ''], rows) : empty('还没有渠道'));
}

function channelEditor(channel) {
  let type = channel?.config.type ?? Object.keys(CHANNELS)[0];
  // 连接参数各类型同名的共用，切换类型时不丢已填的内容；通知样式各管各的，切换时清掉
  const values = { ...channel?.config };
  const items = () => [...CHANNELS[type].fields, ...CHANNELS[type].style];
  const config = () => ({ type, ...Object.fromEntries(items().map((f) => [f.key, values[f.key] ?? initial(f)])) });

  const box = h('fieldset');
  const renderFields = () => {
    const { fields, style, note } = CHANNELS[type];
    const input = (f) => channelInput(f, values);
    const head = style.length ? [h('h3', {}, '通知样式'), note && hint(note)] : [];
    box.replaceChildren(...fields.map(input), ...head.filter(Boolean), ...style.map(input));
  };
  const switchType = (v) => {
    for (const f of CHANNELS[type].style) delete values[f.key];
    type = v;
    renderFields();
  };

  const name = h('input', { value: channel?.name ?? '', required: true, placeholder: '如：家里的群' });
  const proxy = h('input', { value: channel?.proxy ?? '', placeholder: 'http://127.0.0.1:7890' });
  const types = Object.fromEntries(Object.entries(CHANNELS).map(([k, v]) => [k, v.name]));
  const save = () => {
    const body = { name: name.value, proxy: proxy.value, config: config() };
    return channel ? api('PUT', `/channels/${channel.id}`, body) : api('POST', '/channels', body);
  };
  const test = () => run(() => api('POST', '/channels/test', { proxy: proxy.value, config: config() }), '测试通知已发出');
  dialog(channel ? '编辑渠道' : '新建渠道', [
    field('名称', name),
    field('类型', select(types, type, switchType)),
    box,
    h('h3', {}, '网络'),
    field('代理（可选）', proxy,
      hint('留空直连。国内发 Telegram 等国外服务时填；支持 http、https、socks5，socks5h 由代理解析域名')),
  ], save, [h('button', { type: 'button', onclick: test }, '发送测试')]);
  renderFields();
}

/* ---------- 记录 ---------- */

function status(r, ack) {
  if (r.confirmed_at) return `已于 ${fmt(r.confirmed_at)} 确认`;
  if (r.next_send_at) return r.sent ? `未确认，${fmt(r.next_send_at)} 重发` : '待发送';
  return ack ? '未确认，已停止重发' : '已发送';
}

async function remindersView() {
  const [reminders, tasks] = await Promise.all([api('GET', '/reminders'), api('GET', '/tasks')]);
  const configs = Object.fromEntries(tasks.map((t) => [t.id, t.config]));
  const confirmOne = (r) => run(() => api('POST', `/reminders/${r.id}/confirm`), '已确认').then(render);
  const rows = reminders.map((r) => {
    const c = configs[r.task_id];
    return h('tr', {},
      h('td', {}, c?.name ?? '—'),
      h('td', {}, fmt(r.due_at)),
      h('td', {}, r.sent),
      h('td', {}, status(r, c?.ack), r.error && h('div.error', {}, r.error)),
      h('td.actions', {}, c?.ack && !r.confirmed_at && h('button', { onclick: () => confirmOne(r) }, '确认')));
  });
  return page(
    [h('span.muted', {}, '最近 200 条提醒')],
    reminders.length ? table(['任务', '提醒时间', '已发次数', '状态', ''], rows) : empty('还没有提醒记录'));
}

/* ---------- 节假日 ---------- */

function holidayRows(days) {
  const groups = new Map();
  for (const d of days) {
    if (!groups.has(d.name)) groups.set(d.name, { off: [], work: [] });
    groups.get(d.name)[d.off ? 'off' : 'work'].push(d.date.slice(5));
  }
  return [...groups].map(([name, { off, work }]) =>
    h('tr', {},
      h('td', {}, name),
      h('td', {}, off.length ? `${off[0]} ~ ${off.at(-1)}（${off.length} 天）` : '—'),
      h('td', {}, work.join('、') || '—')));
}

async function calendarView() {
  const years = await api('GET', '/calendar');
  const cards = years.map((y) =>
    h('div.card', {},
      h('h3', {}, `${y.year} 年 `, h('small.muted', {}, `同步于 ${fmt(y.synced_at)}`)),
      table(['节日', '放假', '调休上班'], holidayRows(y.days))));
  return page(
    [h('span.muted', {}, '数据来自 holiday-cn，每天自动同步今明两年')],
    years.length ? cards : empty('还没有节假日数据，暂按周一到周五为工作日'));
}

/* ---------- MCP ---------- */

function mcpView() {
  const url = new URL('mcp', location.href).href;
  const config = h('code');
  const fill = (token) => {
    const server = { url, headers: { Authorization: `Bearer ${token}` } };
    config.textContent = JSON.stringify({ mcpServers: { 'todo-notify': server } }, null, 2);
  };
  const create = () =>
    confirm('生成新令牌？之前生成的会立即作废。') &&
    run(async () => fill((await api('POST', '/mcp/token')).token), '已生成，令牌只显示这一次，请马上复制');
  fill('<点「生成令牌」后填在这里>');
  return page(
    [h('button.primary', { onclick: create }, '生成令牌'), h('span.muted', {}, '接入后 AI 可以查看、增删改你的任务，查看和确认提醒')],
    h('div.card', {},
      h('h3', {}, '客户端配置'),
      h('pre', {}, config),
      hint('点一下就全部选中，复制到 AI 客户端的 MCP 配置里，如 ~/.cursor/mcp.json')));
}

/* ---------- 密钥（仅管理员） ---------- */

async function usersView() {
  const users = await api('GET', '/users');
  const remove = (u) =>
    confirm(`删除「${u.name}」的密钥？他的渠道、任务和提醒记录会一并删除。`) &&
    run(() => api('DELETE', `/users/${u.id}`), '已删除').then(render);
  const rows = users.map((u) =>
    h('tr', {},
      h('td', {}, u.name),
      h('td', {}, h('code', {}, u.key)),
      h('td', {}, fmt(u.created_at)),
      h('td.actions', {}, h('button.danger', { onclick: () => remove(u) }, '删除'))));
  return page(
    [h('button.primary', { onclick: () => userEditor() }, '新建密钥'), h('span.muted', {}, '每个密钥各管各的渠道和任务；管理员密钥不在此列')],
    users.length ? table(['名称', '密钥', '创建时间', ''], rows) : empty('还没有其他密钥'));
}

function userEditor() {
  const name = h('input', { required: true, placeholder: '如：张三' });
  const key = h('input', { placeholder: '留空自动生成', pattern: '[!-~]{8,}', autocomplete: 'off' });
  dialog('新建密钥', [
    field('名称', name),
    field('密钥（可选）', key, hint('英文字母、数字和英文符号，不能有空格，至少 8 位')),
  ], () => api('POST', '/users', { name: name.value, key: key.value }));
}

/* ---------- 路由与登录 ---------- */

const views = {
  tasks: tasksView,
  notify: notifyView,
  channels: channelsView,
  reminders: remindersView,
  calendar: calendarView,
  mcp: mcpView,
  users: usersView,
};

async function render() {
  const key = location.hash.slice(1);
  const name = Object.hasOwn(views, key) ? key : 'tasks';
  for (const a of document.querySelectorAll('nav a')) a.classList.toggle('active', a.hash === `#${name}`);
  try {
    $('#view').replaceChildren(await views[name]());
  } catch (e) {
    $('#view').replaceChildren(empty(e.message));
  }
}

function showLogin() {
  $('#app').hidden = true;
  $('#login').hidden = false;
  $('#login input').focus();
}

/** 取当前登录的人和服务端信息，进入面板；没登录、登录已失效或连不上就显示登录框。 */
async function start() {
  if (!localStorage.getItem(TOKEN)) return showLogin();
  try {
    [me, meta] = await Promise.all([api('GET', '/me'), api('GET', '/meta')]);
  } catch (e) {
    toast(e.message, true);
    return showLogin();
  }
  CHANNELS = Object.fromEntries(meta.channels.map((c) => [c.type, c]));
  $('#me').textContent = me.name;
  $('nav a[href="#users"]').hidden = !me.admin;
  $('#login').hidden = true;
  $('#app').hidden = false;
  render();
}

$('#login form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const form = e.currentTarget;
  const login = async () => localStorage.setItem(TOKEN, (await api('POST', '/login', { key: form.key.value })).token);
  if (await run(login)) {
    form.reset();
    start();
  }
});
$('#logout').addEventListener('click', async () => {
  await run(() => api('POST', '/logout'));
  localStorage.removeItem(TOKEN);
  showLogin();
});
window.addEventListener('hashchange', render);
start();
