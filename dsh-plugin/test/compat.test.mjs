import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'

// The manifest is the one place DSH reads a declared version floor. A range
// with an upper bound makes every future DSH release a tmax release, even when
// no surface changed, so the contract is a floor and nothing else.
const manifest = JSON.parse(await readFile(new URL('../../package.json', import.meta.url), 'utf8'))

function parse(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/u.exec(version)
  assert.ok(match, `test version "${version}" is a semantic version`)
  return {
    numbers: [Number(match[1]), Number(match[2]), Number(match[3])],
    prerelease: match[4] === undefined ? [] : match[4].split('.'),
  }
}

function compare(left, right) {
  for (let index = 0; index < 3; index += 1) {
    if (left.numbers[index] !== right.numbers[index]) return left.numbers[index] < right.numbers[index] ? -1 : 1
  }
  if (left.prerelease.length === 0 && right.prerelease.length === 0) return 0
  if (left.prerelease.length === 0) return 1
  if (right.prerelease.length === 0) return -1
  const length = Math.max(left.prerelease.length, right.prerelease.length)
  for (let index = 0; index < length; index += 1) {
    const a = left.prerelease[index]
    const b = right.prerelease[index]
    if (a === undefined) return -1
    if (b === undefined) return 1
    if (a === b) continue
    const aNumeric = /^\d+$/u.test(a)
    const bNumeric = /^\d+$/u.test(b)
    if (aNumeric && bNumeric) return Number(a) < Number(b) ? -1 : 1
    if (aNumeric !== bNumeric) return aNumeric ? -1 : 1
    return a < b ? -1 : 1
  }
  return 0
}

/** The comparators this manifest is allowed to use; an upper bound is rejected. */
function satisfies(version, range) {
  const comparators = range.trim().split(/\s+/u)
  assert.ok(comparators.length > 0, 'the range is not empty')
  for (const comparator of comparators) {
    assert.ok(comparator.startsWith('>='), `unsupported comparator "${comparator}"`)
    if (compare(parse(version), parse(comparator.slice(2))) < 0) return false
  }
  return true
}

test('the declared DSH range is a floor, not a per-release ceiling', () => {
  const range = manifest.engines?.dsh
  assert.equal(typeof range, 'string')
  assert.equal(range.includes('<'), false, 'an upper bound forces a release for every newer DSH')
  assert.equal(range.startsWith('>='), true)
})

test('the declared floor accepts the tested releases and later ones', () => {
  const range = manifest.engines.dsh
  for (const version of [
    '0.2.3-alpha.2',
    '0.2.3-alpha.3',
    '0.2.3-alpha.4',
    '0.2.3-rc.1',
    '0.3.0-alpha.1',
    '0.3.0-rc.1',
    '0.3.0',
    '0.3.9',
    '0.9.9',
    '1.0.0',
  ]) {
    assert.equal(satisfies(version, range), true, `DSH ${version} is accepted`)
  }
})

test('the declared floor rejects releases older than the tested baseline', () => {
  const range = manifest.engines.dsh
  for (const version of ['0.2.2', '0.2.2-rc.5', '0.2.3-alpha.1', '0.2.3-alpha.0', '0.1.9']) {
    assert.equal(satisfies(version, range), false, `DSH ${version} is rejected`)
  }
})
