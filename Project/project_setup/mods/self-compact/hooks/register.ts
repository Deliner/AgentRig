import type { EngineInterface, Register } from 'claude-code'
import { SUMMARY_RULE } from './summary-rule'

const TOOL = 'mcp__self-compact__compact'
const PREFIX = '[self-compact] The conversation was just compacted at your own request.'

type Job = { instructions: string; resume?: string; tries: number }
let pending: Job | undefined
let turnId: string | undefined

const text = (v: unknown) => (typeof v === 'string' && v.trim() ? v.trim() : undefined)
const reason = (error: unknown) => (error instanceof Error ? error.message : String(error))

const DESCRIPTION = `Compact (summarize) THIS conversation yourself, as if the user typed /compact.

The call interrupts the current turn and compacts at once, so call it last: save what must survive before it. The summary rule of the rig is always sent first.

Call it when AgentRig requires compaction after a merge, or when the user asks for it.

Arguments:
- instructions: what else the summary must keep, such as file paths or open TODOs. Written like the text after /compact.
- resume: if work should continue after compaction, the prompt to send yourself once the summary is in place (e.g. "Continue with step 3: wire the API client into the settings page"). Leave it out to wait for the user; an active /goal continues either way.

Main conversation only; subagents cannot use it.`

function failed($: EngineInterface, why: string): void {
  $.ui.status(undefined)
  $.ui.toast(`self-compact: not compacted: ${why}. Call compact again to retry.`)
}

async function continuation($: EngineInterface, job: Job): Promise<string | undefined> {
  if (job.resume) return `${PREFIX} Continue: ${job.resume}`
  const goal = await $.command.run({ command: 'goal' })
  if (/^Goal (active|paused)/.test(goal.text ?? '')) return `${PREFIX} Continue working on the goal.`
  return undefined
}

async function compactNow($: EngineInterface, job: Job): Promise<void> {
  let done
  try {
    done = await $.session.compact({ instructions: job.instructions })
  } catch (error) {
    // The interrupted turn may not have wound down yet.
    job.tries += 1
    if (job.tries <= 5) $.clock.after(1000, () => void compactNow($, job))
    else failed($, reason(error))
    return
  }
  if (done.skip !== undefined) {
    failed($, done.skip)
    return
  }
  $.ui.status(undefined)
  const sizes =
    done.tokensBefore !== undefined && done.tokensAfter !== undefined
      ? ` ${Math.round(done.tokensBefore / 1000)}k → ${Math.round(done.tokensAfter / 1000)}k tokens`
      : ''
  $.ui.toast(`self-compact: conversation compacted${sizes}`)
  try {
    const next = await continuation($, job)
    if (next !== undefined) await $.prompt.submit({ text: next })
  } catch (error) {
    $.ui.toast(`self-compact: compacted, but work did not continue: ${reason(error)}`)
  }
}

async function interrupt($: EngineInterface, running: string): Promise<void> {
  try {
    await $.turn.abort({ turnId: running })
  } catch (error) {
    $.ui.toast(`self-compact: the turn goes on, compaction waits for its end: ${reason(error)}`)
  }
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.tool.register({
      name: 'compact',
      description: DESCRIPTION,
      isDeferred: false,
      inputSchema: {
        type: 'object',
        properties: {
          instructions: {
            type: 'string',
            description: 'What else the summary must keep, as typed after /compact.',
          },
          resume: {
            type: 'string',
            description: 'Prompt to send yourself after compaction to keep working. Omit to wait for the user.',
          },
        },
      },
    })
    return next(e)
  })

  on('turn.start', async ($, e, next) => {
    if (e.agentId === undefined) turnId = e.turnId
    return next(e)
  })

  on('tool.run', { tool: TOOL }, async ($, e) => {
    if (e.agentId !== undefined) {
      return { deny: 'Only the main conversation can compact itself; a subagent cannot.' }
    }
    const args = e as unknown as Record<string, unknown>
    const instructions = [SUMMARY_RULE, text(args.instructions)].filter(Boolean).join('\n\n')
    pending = { instructions, resume: text(args.resume), tries: 0 }
    $.ui.status('self-compact: interrupting the turn to compact')
    const running = turnId
    // After the result is recorded, so the call itself is not reported as interrupted.
    if (running !== undefined) $.clock.after(100, () => void interrupt($, running))
    return { result: 'Compacting now: this turn is interrupted. Write nothing more.' }
  }).catch(() => ({ deny: 'self-compact: could not start the compaction.' }))

  on('turn.complete', async ($, e, next) => {
    const answered = await next(e)
    if (e.agentId !== undefined || pending === undefined) return answered
    const job = pending
    pending = undefined
    $.ui.status('self-compact: compacting…')
    $.clock.after(300, () => void compactNow($, job))
    return answered
  })
}
