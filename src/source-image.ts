import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

export type Notice = 'windows10SupportEnded' | 'arm64Untested'

export type SourceImage = {
  windows: '10' | '11'
  architecture: 'x64' | 'arm64'
  build: number
  revision: number
  editions: { index: number; name: string; language: string }[]
  preselectedEdition: number
  notices: Notice[]
}

export type SourceProblem =
  | { kind: 'notClient' | 'architecture' | 'mixedEditions' }
  | { kind: 'tooOld'; build: number }
  | { kind: 'needsAdministrator' | 'administratorRefused' | 'notInstallationMedia' }
  | { kind: 'failed'; message: string }

export const toProblem = <Problem = SourceProblem>(error: unknown): Problem | SourceProblem =>
  typeof error === 'object' && error !== null && 'kind' in error
    ? (error as Problem)
    : { kind: 'failed', message: String(error) }

export const chooseIso = () =>
  open({ multiple: false, filters: [{ name: 'Windows ISO', extensions: ['iso'] }] })

export const chooseFolder = () => open({ directory: true, multiple: false })

export const identifySource = (path: string) => invoke<SourceImage>('identify_source', { path })

export const restartAsAdministrator = (path: string) =>
  invoke<void>('restart_as_administrator', { path })

export const sourceFromRestart = () => invoke<string | null>('source_from_restart')
