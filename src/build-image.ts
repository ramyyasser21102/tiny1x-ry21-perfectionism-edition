import { Channel, invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'
import type { SourceProblem } from './source-image'

export type BuildStep = 'copyMedia' | 'exportEdition' | 'createIso' | 'finishIso'

export type StepStatus = 'pending' | 'running' | 'completed' | 'skipped' | 'failed'

export type StepProgress = { step: BuildStep; status: StepStatus }

export type BuildReport = {
  output: string
  records: string
  iso: { sha256: string; bytes: number } | null
  failure: { step: BuildStep; message: string } | null
  warnings: string[]
}

export type ImageTool = 'oscdimg' | 'DISM'

export type BuildProblem =
  | SourceProblem
  | { kind: 'outputExists' | 'outputInvalid' | 'outputInsideSource' | 'editionMissing' }
  | { kind: 'notEnoughSpace'; needed: number; free: number }
  | { kind: 'toolMissing' | 'toolUntrusted'; tool: ImageTool }
  | { kind: 'toolOutdated'; tool: ImageTool; version: string; needed: string }

export const isAdministrator = () => invoke<boolean>('is_administrator')

export const chooseOutput = (name: string) =>
  save({ defaultPath: `${name}.iso`, filters: [{ name: 'Windows ISO', extensions: ['iso'] }] })

export const buildImage = (
  request: { source: string; edition: number; output: string },
  onProgress: (progress: StepProgress) => void,
) => invoke<BuildReport>('build_image', { request, onProgress: new Channel(onProgress) })
