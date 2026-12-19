import { useState } from 'react'
import {
  type BuildProblem,
  type BuildReport,
  buildImage,
  chooseOutput,
  isAdministrator,
  type StepProgress,
} from './build-image'
import { buildProblemMessage, stepNames } from './messages'
import { Refusal } from './Refusal'
import { toProblem } from './source-image'

type BuildProps = {
  source: string
  edition: { index: number; name: string }
  isBuilding: boolean
  onBuildingChange: (isBuilding: boolean) => void
}

export function Build({ source, edition, isBuilding, onBuildingChange }: BuildProps) {
  const [steps, setSteps] = useState<StepProgress[]>([])
  const [report, setReport] = useState<BuildReport>()
  const [problem, setProblem] = useState<BuildProblem>()

  const showProgress = (progress: StepProgress) =>
    setSteps((steps) =>
      steps.some(({ step }) => step === progress.step)
        ? steps.map((current) => (current.step === progress.step ? progress : current))
        : [...steps, progress],
    )

  const build = async () => {
    onBuildingChange(true)
    setSteps([])
    setReport(undefined)
    setProblem(undefined)
    try {
      if (!(await isAdministrator())) {
        setProblem({ kind: 'needsAdministrator' })
        return
      }
      const output = await chooseOutput(edition.name)
      if (output === null) return
      setReport(await buildImage({ source, edition: edition.index, output }, showProgress))
    } catch (error) {
      setProblem(toProblem<BuildProblem>(error))
    } finally {
      onBuildingChange(false)
    }
  }

  return (
    <div className="build">
      <button type="button" disabled={isBuilding} onClick={build}>
        Build the ISO
      </button>
      {steps.length > 0 && (
        <ol aria-label="Build steps" aria-live="polite">
          {steps.map(({ step, status }) => (
            <li key={step} data-status={status}>{`${stepNames[step]}: ${status}`}</li>
          ))}
        </ol>
      )}
      {problem && (
        <Refusal
          path={source}
          message={buildProblemMessage(problem)}
          canRestart={problem.kind === 'needsAdministrator'}
          describe={buildProblemMessage}
        />
      )}
      {report && <Result report={report} />}
    </div>
  )
}

function Result({ report }: { report: BuildReport }) {
  return (
    <>
      {report.failure && (
        <div role="alert" className="refusal">
          <p>{`The build stopped at “${stepNames[report.failure.step]}”. ${report.failure.message}`}</p>
          <p className="path">{`Logs and report: ${report.records}`}</p>
        </div>
      )}
      {report.iso && (
        <section>
          <h2>Your ISO is ready</h2>
          <dl>
            <dt>File</dt>
            <dd className="path">{report.output}</dd>
            <dt>SHA-256</dt>
            <dd className="path">{report.iso.sha256}</dd>
            <dt>Logs and report</dt>
            <dd className="path">{report.records}</dd>
          </dl>
        </section>
      )}
      {report.warnings.map((warning) => (
        <p key={warning} className="notice">
          {warning}
        </p>
      ))}
    </>
  )
}
