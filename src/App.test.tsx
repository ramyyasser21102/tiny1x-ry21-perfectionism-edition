import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, test } from 'vitest'
import { App } from './App'
import type { SourceImage, SourceProblem } from './source-image'

const isoPath = 'C:\\isos\\windows.iso'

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
}

function startApp({
  identify,
  restart,
  restartedWith,
  chosen = isoPath,
  openDialog = () => chosen,
}: Backend) {
  const calls: { command: string; path: unknown }[] = []
  mockIPC((command, payload) => {
    calls.push({ command, path: (payload as { path?: string } | undefined)?.path })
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
