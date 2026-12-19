import { useCallback, useEffect, useState } from 'react'
import { noticeMessages, problemMessage } from './messages'
import {
  chooseFolder,
  chooseIso,
  identifySource,
  restartAsAdministrator,
  type SourceImage,
  type SourceProblem,
  sourceFromRestart,
} from './source-image'

type Source =
  | { status: 'none' }
  | { status: 'reading'; path: string }
  | { status: 'identified'; path: string; image: SourceImage }
  | { status: 'refused'; path?: string; problem: SourceProblem }

const isSourceProblem = (error: unknown): error is SourceProblem =>
  typeof error === 'object' && error !== null && 'kind' in error

const toProblem = (error: unknown): SourceProblem =>
  isSourceProblem(error) ? error : { kind: 'failed', message: String(error) }

export function App() {
  const [source, setSource] = useState<Source>({ status: 'none' })

  const openSource = useCallback(async (choosePath: () => Promise<string | null>) => {
    let path: string | undefined
    try {
      path = (await choosePath()) ?? undefined
      if (path === undefined) return
      setSource({ status: 'reading', path })
      setSource({ status: 'identified', path, image: await identifySource(path) })
    } catch (error) {
      setSource({ status: 'refused', path, problem: toProblem(error) })
    }
  }, [])

  useEffect(() => {
    openSource(sourceFromRestart)
  }, [openSource])

  const isReading = source.status === 'reading'

  return (
    <main>
      <h1>Choose your Windows</h1>
      <p>Open an official Windows 10 or 11 ISO, or a folder you extracted one to.</p>
      <div className="actions">
        <button type="button" disabled={isReading} onClick={() => openSource(chooseIso)}>
          Choose an ISO
        </button>
        <button type="button" disabled={isReading} onClick={() => openSource(chooseFolder)}>
          Choose a folder
        </button>
      </div>
      {source.status !== 'none' && source.path && <p className="path">{source.path}</p>}
      <p role="status">{isReading && 'Reading the image…'}</p>
      {source.status === 'identified' && <ImageDetails key={source.path} image={source.image} />}
      {source.status === 'refused' && <Refusal path={source.path} problem={source.problem} />}
    </main>
  )
}

function ImageDetails({ image }: { image: SourceImage }) {
  const [editionIndex, setEditionIndex] = useState(image.preselectedEdition)
  const edition = image.editions.find(({ index }) => index === editionIndex)

  return (
    <section>
      <h2>Windows {image.windows}</h2>
      <dl>
        <dt>Build</dt>
        <dd>{`${image.build}.${image.revision}`}</dd>
        <dt>Processor</dt>
        <dd>{image.architecture === 'x64' ? 'x64' : 'ARM64'}</dd>
        <dt>Language</dt>
        <dd>{edition?.language}</dd>
      </dl>
      <label>
        Edition
        <select
          value={editionIndex}
          onChange={(event) => setEditionIndex(Number(event.target.value))}
        >
          {image.editions.map(({ index, name }) => (
            <option key={index} value={index}>
              {name}
            </option>
          ))}
        </select>
      </label>
      {image.notices.map((notice) => (
        <p key={notice} className="notice">
          {noticeMessages[notice]}
        </p>
      ))}
    </section>
  )
}

function Refusal({ path, problem }: { path?: string; problem: SourceProblem }) {
  const [restartProblem, setRestartProblem] = useState<SourceProblem>()

  const restart = async (path: string) => {
    setRestartProblem(undefined)
    try {
      await restartAsAdministrator(path)
    } catch (error) {
      setRestartProblem(toProblem(error))
    }
  }

  return (
    <div role="alert" className="refusal">
      <p>{problemMessage(problem)}</p>
      {restartProblem && <p>{problemMessage(restartProblem)}</p>}
      {problem.kind === 'needsAdministrator' && path && (
        <button type="button" onClick={() => restart(path)}>
          Restart as administrator
        </button>
      )}
    </div>
  )
}
