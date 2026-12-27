// 模拟宿主自测：建任务目录 → 准备示例输入 → 调用入口 → 校验响应与产物。
// 用法：node test/selftest.mjs   （在能力目录内执行）
import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'

const root = join(import.meta.dirname, '..')
const manifest = readFileSync(join(root, 'capability.toml'), 'utf8')
const pick = (re) => manifest.match(re)?.[1]
const capId = pick(/^id\s*=\s*"([^"]+)"/m)
const entry = pick(/^entry\s*=\s*"([^"]+)"/m)
const operation = (pick(/^operations\s*=\s*\[(.*?)\]/m) || '').match(/"([^"]+)"/)?.[1]
const entryPath = join(root, entry)
const sha = (p) => createHash('sha256').update(readFileSync(p)).digest('hex')

const task = mkdtempSync(join(tmpdir(), 'aip-selftest-'))
mkdirSync(join(task, 'in')); mkdirSync(join(task, 'out'))
const sample = join(task, 'in', 'sample.md')
writeFileSync(sample, '# 示例\n\n这是一段用来自测的正文。\n')
const request = { protocol: 1, capability: capId, operation, request_id: randomUUID(), output_dir: 'out',
  inputs: [{ path: 'in/sample.md', sha256: sha(sample) }], options: {} }
writeFileSync(join(task, 'request.json'), JSON.stringify(request, null, 2))

console.log(`能力 ${capId} · 操作 ${operation} · 入口 ${entry}`)
console.log(`任务目录 ${task}`)
const isJs = /\.(mjs|js)$/.test(entry)
const cmd = isJs ? [process.execPath, entryPath] : [entryPath]
const shell = !isJs && process.platform === 'win32'   // .cmd 需要经 shell 执行
const started = Date.now()
const proc = spawnSync(cmd[0], cmd.slice(1), { cwd: task, input: JSON.stringify(request), timeout: 120000, shell })
console.log(`退出码 ${proc.status} · 用时 ${((Date.now() - started) / 1000).toFixed(2)}s`)
if (proc.stderr?.length) console.log('---- stderr ----\n' + proc.stderr.toString().trim())
if (proc.error) console.log(`无法启动入口：${proc.error.message}`)
const problems = []
if (proc.status !== 0) problems.push(`退出码必须为 0，实际 ${proc.status}`)
let resp
try { resp = JSON.parse(proc.stdout?.toString() ?? '') } catch (e) { console.log(proc.stdout.toString()); problems.push(`stdout 不是单个 JSON：${e}`) }
if (resp) {
  if (resp.protocol !== 1) problems.push('protocol 必须为 1')
  if (resp.request_id !== request.request_id) problems.push('request_id 与请求不一致')
  if (resp.ok === true) {
    for (const a of resp.artifacts ?? []) {
      const full = join(task, a.path)
      if (!full.startsWith(join(task, 'out'))) { problems.push(`产物越出 output_dir：${a.path}`); continue }
      try {
        if (sha(full) !== String(a.sha256).toLowerCase()) problems.push(`产物摘要不匹配：${a.path}`)
        else console.log(`✓ 产物 ${a.path} (${a.kind})`)
      } catch { problems.push(`产物不存在：${a.path}`) }
    }
  } else if (!resp.error) problems.push('ok:false 时必须带 error')
  else console.log(`能力返回失败：${JSON.stringify(resp.error)}`)
}
rmSync(task, { recursive: true, force: true })
for (const p of problems) console.log('✗ ' + p)
console.log(problems.length ? '自测未通过。' : '自测通过。可以把目录打成 ZIP 安装（capability.toml 放在压缩包根）。')
process.exit(problems.length ? 1 : 0)
