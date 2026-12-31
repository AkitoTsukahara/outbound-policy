'use strict';
const { Evaluator, core_version } = require('./dist/bindings.js');
if (core_version() !== require('./package.json').version) throw new Error('core_version_mismatch');

class Policy {
  #core;
  constructor(json) {
    if (typeof json !== 'string') throw new TypeError('config_invalid');
    this.#core = new Evaluator(json);
  }

  evaluate(observation) {
    if (!this.#core) throw new Error('policy_closed');
    let input;
    try {
      input = JSON.stringify(observation);
    } catch {
      throw new TypeError('invalid_observation');
    }
    if (!input) throw new TypeError('invalid_observation');
    return JSON.parse(this.#core.evaluate(input));
  }

  close() {
    this.#core?.free();
    this.#core = undefined;
  }
}

exports.Policy = Policy;
