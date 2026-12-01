// HFS volumes read and written through hfsutils, until MacLoom's own reader
// (macloom-hfs) can take its place -- and then hfsutils is what it is checked
// against. Files go in and out as MacBinary (`hcopy -m`), keeping both forks
// and the Finder info.
//
// hfsutils is used where it is installed, and otherwise from the Retro68
// image, which carries it (build-probes.mjs). hfsutils keeps the volume it
// has mounted in $HOME/.hcwd, so each call is one shell that mounts the image
// and acts on it: the same in a throwaway container as on the host, and two
// volumes never confused.

import { has, root, run } from './lib.mjs';
import { RETRO68 } from './retro68.mjs';

const quote = (s) => `'${String(s).replaceAll("'", "'\\''")}'`;
const local = has('hmount');

/** Runs hfsutils commands, each an array of words, after mounting `image`;
 * answers the last one's output. */
function hfsutils(image, commands) {
  const line = (c) => c.map(quote).join(' ');
  const shell = `${line(['hmount', image])} >/dev/null && ${commands.map(line).join(' && ')}; status=$?; humount >/dev/null 2>&1; exit $status`;
  if (local) return run('sh', ['-c', shell]).stdout;
  // The whole repository is mounted at its own path, so paths need no change.
  return run('docker', [...container(), 'sh', '-c', shell]).stdout.replace(/^Using multiversal interfaces\n/, '');
}

const container = () => ['run', '--rm', '--user', `${process.getuid()}:${process.getgid()}`, '-e', 'HOME=/tmp', '-v', `${root}:${root}`, '-w', root, RETRO68];

export function hfs(image) {
  return {
    format: (label) => (local ? run('hformat', ['-l', label, image]) : run('docker', [...container(), 'hformat', '-l', label, image])),
    ls: (path) => hfsutils(image, [['hls', '-1a', path]]).split('\n').filter(Boolean),
    copyOut: (path, to, mode = '-m') => hfsutils(image, [['hcopy', mode, path, to]]),
    copyIn: (from, path, mode = '-m') => hfsutils(image, [['hcopy', mode, from, path]]),
    mkdir: (path) => hfsutils(image, [['hmkdir', path]]),
    bless: (folder) => hfsutils(image, [['hattrib', '-b', folder]]),
    attrib: (path, flags) => hfsutils(image, [['hattrib', ...flags, path]]),
    dir: (path) => hfsutils(image, [['hdir', path]]),
    vol: () => hfsutils(image, [['hvol']]),
    rename: (from, to) => hfsutils(image, [['hrename', from, to]]),
  };
}
