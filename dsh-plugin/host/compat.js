// DSH surfaces the plugin can use but does not require.
//
// DSH's plugin API is still pre-1.0: a release may rename a Host package, move
// the Loader's tree, or remove a helper. The page's own facts come from the
// tmax executable and the web-server service, so a missing helper only disables
// one feature. Resolve every helper once, record what is missing, and let the
// caller degrade that surface instead of failing the whole plugin.

/** Maximum characters of one diagnostic message; DSH error text can be long. */
const NOTE_LIMIT = 240

function text(value) {
  return typeof value === 'string' && value !== '' ? value : null
}

function bounded(value, limit = NOTE_LIMIT) {
  const source = typeof value === 'string' ? value.replace(/\s+/gu, ' ').trim() : ''
  return source.length > limit ? `${source.slice(0, limit - 1)}…` : source
}

function note(surface, code, message) {
  return { surface, code, message: bounded(message) || code }
}

/** The Loader tree a Host plugin gets from Cordis, when this DSH still exposes it. */
export function loaderTree(ctx) {
  try {
    return ctx?.fiber?.entry?.parent?.tree
  } catch {
    return undefined
  }
}

/**
 * Resolve the DSH-owned helpers the plugin knows how to use.
 *
 * Each import is independent: one renamed package never prevents the others
 * from loading. A missing Loader tree skips all of them and records one note
 * for each surface that depends on it.
 * @param {object} ctx - the Host plugin context
 * @returns {Promise<{tree: object|undefined, credentials: object|undefined, tools: object|undefined, parseEntryYaml: Function|undefined, notes: object[]}>}
 */
export async function resolveHostSupport(ctx) {
  const support = {
    tree: undefined,
    credentials: undefined,
    tools: undefined,
    parseEntryYaml: undefined,
    notes: [],
  }
  const tree = loaderTree(ctx)
  support.tree = tree === null || typeof tree !== 'object' ? undefined : tree
  if (support.tree === undefined || typeof support.tree.import !== 'function') {
    // Without the tree no helper can be resolved, so record one note for each
    // surface: a note per unavailable surface is the read model's contract.
    for (const surface of ['loader', 'credentials', 'tools', 'entryParser']) {
      support.notes.push(note(
        surface,
        'dsh_loader_unavailable',
        surface === 'loader'
          ? 'the DSH Loader tree is unavailable; DSH package helpers are disabled'
          : `the ${surface} helper is unavailable because the DSH Loader tree is unavailable`,
      ))
    }
    return support
  }

  const imports = [
    {
      surface: 'credentials',
      specifier: '@deepseek-ai/dsh-credentials',
      assign: module => { support.credentials = module },
      usable: module => typeof module?.credentialRef === 'function',
    },
    {
      surface: 'tools',
      specifier: '@deepseek-ai/dsh-tools',
      assign: module => { support.tools = module },
      usable: module => typeof module?.defineTool === 'function',
    },
    {
      surface: 'entryParser',
      specifier: '@deepseek-ai/cordis-plugin-include',
      assign: module => { support.parseEntryYaml = module?.parseEntryYaml },
      usable: module => typeof module?.parseEntryYaml === 'function',
    },
  ]

  await Promise.all(imports.map(async entry => {
    try {
      const module = await support.tree.import(entry.specifier)
      if (!entry.usable(module)) {
        support.notes.push(note(
          entry.surface,
          'dsh_helper_unavailable',
          `${entry.specifier} did not export the helper this plugin expects`,
        ))
        return
      }
      entry.assign(module)
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      support.notes.push(note(
        entry.surface,
        'dsh_package_unavailable',
        `${entry.specifier} is unavailable: ${message}`,
      ))
    }
  }))
  return support
}

/**
 * The stable, secret-free compatibility section of the read model.
 *
 * `surfaces` says whether each optional DSH helper resolved; `notes` carries
 * the typed reason for a missing one. Every value is evidence of this load, not
 * a claim about an untested DSH release.
 */
export function compatibilitySection(support) {
  const source = support !== null && typeof support === 'object' ? support : {}
  const available = value => (value ? 'available' : 'unavailable')
  return {
    surfaces: {
      loader: available(typeof source.tree?.import === 'function'),
      credentials: available(typeof source.credentials?.credentialRef === 'function'),
      tools: available(typeof source.tools?.defineTool === 'function'),
      entryParser: available(typeof source.parseEntryYaml === 'function'),
    },
    notes: (Array.isArray(source.notes) ? source.notes : []).map(entry => ({
      surface: text(entry?.surface) ?? 'unknown',
      code: text(entry?.code) ?? 'dsh_surface_unavailable',
      message: text(entry?.message) ?? 'not reported',
    })),
  }
}
