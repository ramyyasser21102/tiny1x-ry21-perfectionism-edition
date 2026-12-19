import { useState } from 'react'
import { restartAsAdministrator, type SourceProblem, toProblem } from './source-image'

type RefusalProps = {
  path?: string
  message: string
  canRestart: boolean
  describe: (problem: SourceProblem) => string
}

export function Refusal({ path, message, canRestart, describe }: RefusalProps) {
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
      <p>{message}</p>
      {restartProblem && <p>{describe(restartProblem)}</p>}
      {canRestart && path && (
        <button type="button" onClick={() => restart(path)}>
          Restart as administrator
        </button>
      )}
    </div>
  )
}
