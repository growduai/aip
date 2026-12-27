#!/usr/bin/env node
// {{NAME}} —— AIP 能力协议 v1 入口。
// 宿主把一次 JSON 请求写入 stdin；这里做完事后把一个 JSON 响应写到 stdout。
// 日志请用 log()（走 stderr），绝不要 console.log 到 stdout。
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const log = (msg) => process.stderr.write(`${msg}\n`)

function respond(value) {
  process.stdout.write(JSON.stringify(value))
  process.stdout.write('\n')
}

function fail(requestId, code, message, retryable = false) {
  respond({ protocol: 1, request_id: requestId, ok: false, error: { code, message, retryable } })
  process.exit(0)
}

const sha256Of = (path) => createHash('sha256').update(readFileSync(path)).digest('hex')

async function main() {
  const chunks = []
  for await (const chunk of process.stdin) chunks.push(chunk)
  let request
  try { request = JSON.parse(Buffer.concat(chunks).toString('utf8')) } catch (e) { log(`请求不是合法 JSON：${e}`); return 1 }
  const requestId = String(request.request_id ?? ''), operation = String(request.operation ?? ''), outputDir = String(request.output_dir ?? '')
  if (!requestId || !operation || !outputDir) return fail(requestId, 'REQUEST_INVALID', '缺少 request_id / operation / output_dir') && 0
  mkdirSync(outputDir, { recursive: true })
  const inputs = request.inputs ?? []
  const options = request.options ?? {}
  const text = inputs.map((i) => readFileSync(i.path, 'utf8')).join('\n')

  try {
    // ===== 在这里实现你的操作：按 operation 分发 =====
    let result
    if (operation === '{{OP}}') {
      result = { chars: [...text].length, lines: text.split('\n').length - 1, operation }
    } else {
      fail(requestId, 'OPERATION_UNSUPPORTED', `未实现操作 ${operation}`)
      return
    }
    // ===============================================

    const outPath = join(outputDir, 'result.json')
    writeFileSync(outPath, JSON.stringify(result, null, 2) + '\n')
    respond({ protocol: 1, request_id: requestId, ok: true,
      artifacts: [{ kind: 'document', path: outPath.split('\\').join('/'), sha256: sha256Of(outPath) }] })
  } catch (e) {
    log(`处理失败：${e}`)
    fail(requestId, 'INTERNAL', String(e))
  }
}

main().then(() => process.exit(0)).catch((e) => { log(`${e}`); process.exit(1) })
