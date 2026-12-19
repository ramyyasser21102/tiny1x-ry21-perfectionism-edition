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
