import type { BuildProblem, BuildStep, ImageTool } from './build-image'
import type { Notice, SourceProblem } from './source-image'

const supported = 'Use Windows 10 22H2 or Windows 11 22H2 or newer.'

export const noticeMessages: Record<Notice, string> = {
  windows10SupportEnded:
    'Free support for Windows 10 has ended. Without extended updates, it no longer gets security fixes.',
  arm64Untested: 'ARM64 images are untested. Installing one may fail.',
}

export function problemMessage(problem: SourceProblem): string {
  switch (problem.kind) {
    case 'tooOld':
      return `Windows build ${problem.build} is too old. ${supported}`
    case 'notClient':
      return `This is Windows Server or another special version. ${supported}`
    case 'architecture':
      return 'This processor type is not supported. Use a 64-bit (x64) image, or ARM64 for Windows 11.'
    case 'mixedEditions':
      return 'This source mixes different Windows versions. Use an official Microsoft ISO.'
    case 'notInstallationMedia':
      return 'There is no Windows installation image here, or it is damaged. Use an official Microsoft ISO.'
    case 'needsAdministrator':
      return 'This looks like Windows 10. Its exact version is only visible inside the image, and Windows allows only an administrator to read it.'
    case 'administratorRefused':
      return 'Without administrator rights, Windows 10 images cannot be identified. You can try again or choose a Windows 11 image.'
    case 'failed':
      return `The source could not be read. ${problem.message}`
  }
}

export const stepNames: Record<BuildStep, string> = {
  copyMedia: 'Copy the installation files',
  exportEdition: 'Export the edition',
  createIso: 'Create the bootable ISO',
  finishIso: 'Check and save the ISO',
}

const toolFixes: Record<ImageTool, string> = {
  oscdimg: 'Install the Deployment Tools from the latest Windows ADK, then try again.',
  DISM: 'Update Windows, then repair it with “DISM /Online /Cleanup-Image /RestoreHealth”.',
}

const gigabytes = (bytes: number) => `${(bytes / 1024 ** 3).toFixed(1)} GB`

export function buildProblemMessage(problem: BuildProblem): string {
  switch (problem.kind) {
    case 'outputExists':
      return 'This ISO already exists and will not be overwritten. Choose another name.'
    case 'outputInvalid':
      return 'The Built Image must be a file whose name ends in .iso.'
    case 'outputInsideSource':
      return 'Save the Built Image outside the source folder, so that the source stays unchanged.'
    case 'editionMissing':
      return 'The source no longer contains this edition. Open it again.'
    case 'notEnoughSpace':
      return `The build needs about ${gigabytes(problem.needed)} on the drive you save to, but only ${gigabytes(problem.free)} is free.`
    case 'toolMissing':
      return `The image tool ${problem.tool} was not found. ${toolFixes[problem.tool]}`
    case 'toolUntrusted':
      return `The image tool ${problem.tool} has no valid Microsoft signature. ${toolFixes[problem.tool]}`
    case 'toolOutdated':
      return `The image tool ${problem.tool} is version ${problem.version}, but ${problem.needed} or newer is needed. ${toolFixes[problem.tool]}`
    case 'needsAdministrator':
      return 'Building needs administrator rights. After the restart, choose your edition again.'
    case 'administratorRefused':
      return 'Without administrator rights, the ISO cannot be built. You can try again.'
    case 'failed':
      return `The build could not start. ${problem.message}`
    default:
      return problemMessage(problem)
  }
}
