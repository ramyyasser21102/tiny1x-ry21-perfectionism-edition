import { useCallback, useEffect, useState } from 'react'
import { Build } from './Build'
import { noticeMessages, problemMessage } from './messages'
import { Refusal } from './Refusal'
import {
  chooseFolder,
  chooseIso,
  identifySource,
  type SourceImage,
  type SourceProblem,
  sourceFromRestart,
  toProblem,
} from './source-image'

type Source =
  | { status: 'none' }
  | { status: 'reading'; path: string }
  | { status: 'identified'; path: string; image: SourceImage }
  | { status: 'refused'; path?: string; problem: SourceProblem }

export function App() {
  const [source, setSource] = useState<Source>({ status: 'none' })
  const [isBuilding, setIsBuilding] = useState(false)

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
  const isBusy = isReading || isBuilding

  return (
    <main>
      <h1>Choose your Windows</h1>
      <p>Open an official Windows 10 or 11 ISO, or a folder you extracted one to.</p>
      <div className="actions">
        <button type="button" disabled={isBusy} onClick={() => openSource(chooseIso)}>
          Choose an ISO
        </button>
        <button type="button" disabled={isBusy} onClick={() => openSource(chooseFolder)}>
          Choose a folder
        </button>
      </div>
      {source.status !== 'none' && source.path && <p className="path">{source.path}</p>}
      <p role="status">{isReading && 'Reading the image…'}</p>
      {source.status === 'identified' && (
        <ImageDetails
          key={source.path}
          path={source.path}
          image={source.image}
          isBuilding={isBuilding}
          onBuildingChange={setIsBuilding}
        />
      )}
      {source.status === 'refused' && (
        <Refusal
          path={source.path}
          message={problemMessage(source.problem)}
          canRestart={source.problem.kind === 'needsAdministrator'}
          describe={problemMessage}
        />
      )}
    </main>
  )
}

type ImageDetailsProps = {
  path: string
  image: SourceImage
  isBuilding: boolean
  onBuildingChange: (isBuilding: boolean) => void
}

function ImageDetails({ path, image, isBuilding, onBuildingChange }: ImageDetailsProps) {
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
          disabled={isBuilding}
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
      {edition && (
        <Build
          source={path}
          edition={edition}
          isBuilding={isBuilding}
          onBuildingChange={onBuildingChange}
        />
      )}
    </section>
  )
}
