import type { Channel } from '@tauri-apps/api/core'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, test } from 'vitest'
import { App } from './App'
import type { BuildProblem, BuildReport, StepProgress } from './build-image'
import type { SourceImage, SourceProblem } from './source-image'

const isoPath = 'C:\\isos\\windows.iso'
const outputPath = 'D:\\built\\windows 11.iso'

const windows11: SourceImage = {
  windows: '11',
  architecture: 'x64',
  build: 26200,
  revision: 6584,
  editions: [
    { index: 1, name: 'Windows 11 Home', language: 'en-US' },
    { index: 6, name: 'Windows 11 Pro', language: 'en-US' },
  ],
  preselectedEdition: 6,
  notices: [],
}

type Backend = {
  identify: () => unknown
  restart?: () => unknown
  restartedWith?: string
  chosen?: string | null
  openDialog?: () => unknown
  administrator?: boolean
  output?: string | null
  build?: (onProgress: (progress: StepProgress) => void) => unknown
}

function startApp({
  identify,
  restart,
  restartedWith,
  chosen = isoPath,
  openDialog = () => chosen,
  administrator = true,
  output = outputPath,
  build,
}: Backend) {
  const calls: { command: string; path?: unknown; request?: unknown }[] = []
  mockIPC((command, payload) => {
    if (command === 'build_image') {
      const { request, onProgress } = payload as {
        request: unknown
        onProgress: Channel<StepProgress>
      }
      calls.push({ command, request })
      return build?.((progress) => onProgress.onmessage(progress))
    }
    calls.push({ command, path: (payload as { path?: string } | undefined)?.path })
    if (command === 'plugin:dialog|save') return output
    if (command === 'is_administrator') return administrator
    if (command === 'plugin:dialog|open') return openDialog()
    if (command === 'identify_source') return identify()
    if (command === 'restart_as_administrator') return restart?.()
    if (command === 'source_from_restart') return restartedWith ?? null
  })
  render(<App />)
  return calls
}

const refuse = (problem: SourceProblem) => () => Promise.reject(problem)

const chooseIso = () => fireEvent.click(screen.getByRole('button', { name: 'Choose an ISO' }))

afterEach(() => {
  cleanup()
  clearMocks()
})

test('shows what an ISO contains, with Pro preselected', async () => {
  const calls = startApp({ identify: () => windows11 })
  chooseIso()

  expect(await screen.findByRole('heading', { name: 'Windows 11' })).toBeTruthy()
  expect(screen.getByText('26200.6584')).toBeTruthy()
  expect(screen.getByText('x64')).toBeTruthy()
  expect(screen.getByText('en-US')).toBeTruthy()
  expect(screen.getByText(isoPath)).toBeTruthy()
  expect(screen.getByRole<HTMLSelectElement>('combobox', { name: 'Edition' }).value).toBe('6')
  expect(calls).toContainEqual({ command: 'identify_source', path: isoPath })
})

test('lets the user choose another edition', async () => {
  startApp({ identify: () => windows11 })
  chooseIso()
  const edition = await screen.findByRole<HTMLSelectElement>('combobox', { name: 'Edition' })

  fireEvent.change(edition, { target: { value: '1' } })

  expect(edition.value).toBe('1')
})

test('opens an extracted folder', async () => {
  const calls = startApp({ identify: () => windows11, chosen: 'D:\\' })
  fireEvent.click(screen.getByRole('button', { name: 'Choose a folder' }))

  await screen.findByRole('heading', { name: 'Windows 11' })
  expect(calls).toContainEqual({ command: 'identify_source', path: 'D:\\' })
})

test('reports a file dialog that does not open', async () => {
  startApp({ identify: () => windows11, openDialog: () => Promise.reject('The dialog failed') })
  chooseIso()

  expect((await screen.findByRole('alert')).textContent).toMatch(/The dialog failed/)
})

test('does nothing when the user cancels the file dialog', async () => {
  const calls = startApp({ identify: () => windows11, chosen: null })
  chooseIso()

  await expect.poll(() => calls.some((call) => call.command === 'plugin:dialog|open')).toBe(true)
  expect(calls.some((call) => call.command === 'identify_source')).toBe(false)
})

test('shows notices about Windows 10 support and ARM64', async () => {
  startApp({
    identify: () => ({ ...windows11, notices: ['windows10SupportEnded', 'arm64Untested'] }),
  })
  chooseIso()

  expect(await screen.findByText(/free support for Windows 10 has ended/i)).toBeTruthy()
  expect(screen.getByText(/ARM64 images are untested/i)).toBeTruthy()
})

test.each<[SourceProblem, RegExp]>([
  [{ kind: 'tooOld', build: 22000 }, /build 22000 is too old.*Windows 11 22H2 or newer/i],
  [{ kind: 'notClient' }, /Windows Server.*Windows 10 22H2/i],
  [{ kind: 'architecture' }, /64-bit/i],
  [{ kind: 'mixedEditions' }, /different Windows versions.*official/i],
  [{ kind: 'notInstallationMedia' }, /no Windows installation image.*official/i],
  [{ kind: 'failed', message: 'The file was not found' }, /The file was not found/],
])('explains why a source is refused: %o', async (problem, explanation) => {
  startApp({ identify: refuse(problem) })
  chooseIso()

  expect((await screen.findByRole('alert')).textContent).toMatch(explanation)
})

test('explains why administrator rights are needed, then restarts with the same source', async () => {
  const calls = startApp({ identify: refuse({ kind: 'needsAdministrator' }) })
  chooseIso()

  expect((await screen.findByRole('alert')).textContent).toMatch(/Windows 10.*administrator/i)
  fireEvent.click(screen.getByRole('button', { name: 'Restart as administrator' }))

  await expect
    .poll(() => calls)
    .toContainEqual({ command: 'restart_as_administrator', path: isoPath })
})

test('explains a refused administrator prompt and lets the user try again', async () => {
  startApp({
    identify: refuse({ kind: 'needsAdministrator' }),
    restart: refuse({ kind: 'administratorRefused' }),
  })
  chooseIso()
  fireEvent.click(await screen.findByRole('button', { name: 'Restart as administrator' }))

  expect(await screen.findByText(/without administrator rights/i)).toBeTruthy()
  expect(screen.getByRole('button', { name: 'Restart as administrator' })).toBeTruthy()
  expect(screen.getByRole('button', { name: 'Choose an ISO' })).toBeTruthy()
})

test('continues with the same source after restarting', async () => {
  const calls = startApp({ identify: () => windows11, restartedWith: isoPath })

  await screen.findByRole('heading', { name: 'Windows 11' })
  expect(calls).toContainEqual({ command: 'identify_source', path: isoPath })
})

const report: BuildReport = {
  output: outputPath,
  records: 'D:\\built\\windows 11 2026-12-19 21-44-19',
  iso: { sha256: 'ba7816bf', bytes: 3 },
  failure: null,
  warnings: [],
}

const startBuild = async () =>
  fireEvent.click(await screen.findByRole('button', { name: 'Build the ISO' }))

const steps = () => screen.getAllByRole('listitem').map((step) => step.textContent)

test('builds the chosen edition, shows every step and ends with the checksum', async () => {
  let finish = (_: BuildReport) => {}
  const calls = startApp({
    identify: () => windows11,
    build: (onProgress) => {
      onProgress({ step: 'copyMedia', status: 'pending' })
      onProgress({ step: 'exportEdition', status: 'pending' })
      onProgress({ step: 'copyMedia', status: 'running' })
      onProgress({ step: 'copyMedia', status: 'completed' })
      onProgress({ step: 'exportEdition', status: 'running' })
      return new Promise<BuildReport>((resolve) => {
        finish = resolve
      })
    },
  })
  chooseIso()
  const edition = await screen.findByRole<HTMLSelectElement>('combobox', { name: 'Edition' })
  fireEvent.change(edition, { target: { value: '1' } })
  await startBuild()

  await expect
    .poll(steps)
    .toEqual(['Copy the installation files: completed', 'Export the edition: running'])
  expect(calls).toContainEqual({
    command: 'build_image',
    request: { source: isoPath, edition: 1, output: outputPath },
  })
  for (const name of ['Choose an ISO', 'Choose a folder', 'Build the ISO']) {
    expect(screen.getByRole<HTMLButtonElement>('button', { name }).disabled).toBe(true)
  }
  expect(edition.disabled).toBe(true)

  finish({ ...report, warnings: ['The working files could not be removed'] })

  expect(await screen.findByRole('heading', { name: 'Your ISO is ready' })).toBeTruthy()
  expect(screen.getByText(outputPath)).toBeTruthy()
  expect(screen.getByText('ba7816bf')).toBeTruthy()
  expect(screen.getByText(report.records)).toBeTruthy()
  expect(screen.getByText('The working files could not be removed')).toBeTruthy()
  expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Choose an ISO' }).disabled).toBe(
    false,
  )
})

test('names the step that failed and where the logs are', async () => {
  startApp({
    identify: () => windows11,
    build: (onProgress) => {
      onProgress({ step: 'createIso', status: 'failed' })
      onProgress({ step: 'finishIso', status: 'skipped' })
      return { ...report, iso: null, failure: { step: 'createIso', message: 'oscdimg broke' } }
    },
  })
  chooseIso()
  await startBuild()

  const alert = await screen.findByRole('alert')
  expect(alert.textContent).toMatch(/Create the bootable ISO.*oscdimg broke/)
  expect(alert.textContent).toContain(report.records)
  expect(steps()).toEqual(['Create the bootable ISO: failed', 'Check and save the ISO: skipped'])
})

test('asks for administrator rights before the output file', async () => {
  const calls = startApp({ identify: () => windows11, administrator: false })
  chooseIso()
  await startBuild()

  expect((await screen.findByRole('alert')).textContent).toMatch(/building.*administrator/i)
  expect(calls.some(({ command }) => command === 'plugin:dialog|save')).toBe(false)
  fireEvent.click(screen.getByRole('button', { name: 'Restart as administrator' }))
  await expect
    .poll(() => calls)
    .toContainEqual({ command: 'restart_as_administrator', path: isoPath })
})

test('explains a refused administrator prompt before a build', async () => {
  startApp({
    identify: () => windows11,
    administrator: false,
    restart: refuse({ kind: 'administratorRefused' }),
  })
  chooseIso()
  await startBuild()
  fireEvent.click(await screen.findByRole('button', { name: 'Restart as administrator' }))

  expect(await screen.findByText(/ISO cannot be built/i)).toBeTruthy()
})

test('does not build when the user cancels the save dialog', async () => {
  const calls = startApp({ identify: () => windows11, output: null })
  chooseIso()
  await startBuild()

  await expect.poll(() => calls.some((call) => call.command === 'plugin:dialog|save')).toBe(true)
  await expect
    .poll(() => screen.getByRole<HTMLButtonElement>('button', { name: 'Build the ISO' }).disabled)
    .toBe(false)
  expect(calls.some((call) => call.command === 'build_image')).toBe(false)
})

const GIB = 1024 ** 3

test.each<[BuildProblem, RegExp]>([
  [{ kind: 'outputExists' }, /already exists.*another name/i],
  [{ kind: 'outputInvalid' }, /Built Image.*\.iso/],
  [{ kind: 'outputInsideSource' }, /Built Image outside the source folder/],
  [{ kind: 'editionMissing' }, /edition/i],
  [{ kind: 'notEnoughSpace', needed: 15 * GIB, free: 2.5 * GIB }, /15\.0 GB.*2\.5 GB/],
  [{ kind: 'toolMissing', tool: 'oscdimg' }, /Deployment Tools.*Windows ADK/i],
  [{ kind: 'toolMissing', tool: 'DISM' }, /Windows.*DISM \/Online/i],
  [{ kind: 'toolUntrusted', tool: 'oscdimg' }, /signature.*Windows ADK/i],
  [
    { kind: 'toolOutdated', tool: 'oscdimg', version: '2.55.0.0', needed: '2.56.0.0' },
    /2\.55\.0\.0.*2\.56\.0\.0.*Windows ADK/i,
  ],
  [{ kind: 'tooOld', build: 22000 }, /build 22000 is too old/i],
  [{ kind: 'failed', message: 'The drive is gone' }, /could not start.*The drive is gone/i],
])('explains why a build cannot start: %o', async (problem, explanation) => {
  startApp({ identify: () => windows11, build: () => Promise.reject(problem) })
  chooseIso()
  await startBuild()

  expect((await screen.findByRole('alert')).textContent).toMatch(explanation)
})
