import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const [tarball] = process.argv.slice(2);
if (!tarball) {
  console.error('Usage: node scripts/smoke-pack.mjs <npm-tarball>');
  process.exit(2);
}
const repoRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '../..',
);
const testRegistry = path.join(repoRoot, 'registry', 'registry.json');
const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'friladd-npm-smoke-'));
const consumer = path.join(tempRoot, 'consumer');
fs.mkdirSync(consumer);
fs.writeFileSync(
  path.join(consumer, 'package.json'),
  JSON.stringify({
    name: 'friladd-smoke-consumer',
    private: true,
    version: '0.0.0',
  }),
);

function run(command, args, cwd, env = {}) {
  const result = spawnSync(command, args, {
    cwd,
    env: { ...process.env, ...env },
    encoding: 'utf8',
    stdio: 'pipe',
    shell: process.platform === 'win32',
  });
  if (result.error) throw result.error;
  return result;
}

try {
  const install = run(
    'npm',
    [
      'install',
      '--no-audit',
      '--no-fund',
      '--ignore-scripts',
      path.resolve(tarball),
    ],
    consumer,
  );
  assert.equal(install.status, 0, `${install.stdout}\n${install.stderr}`);
  const installedPackage = path.join(consumer, 'node_modules', 'friladd');
  assert.equal(
    fs.existsSync(path.join(installedPackage, 'registry')),
    false,
    'The published npm package must not contain the repository test registry',
  );
  const packedPackage = JSON.parse(
    fs.readFileSync(path.join(installedPackage, 'package.json'), 'utf8'),
  );
  assert.equal(packedPackage.name, 'friladd');
  assert.deepEqual(packedPackage.bin, {
    friladd: 'bin/friladd.js',
  });
  const nativeExecutables = fs.readdirSync(path.join(installedPackage, 'native')).sort();
  const supportedExecutables = [
    'friladd-aarch64-apple-darwin',
    'friladd-x86_64-apple-darwin',
    'friladd-x86_64-pc-windows-msvc.exe',
    'friladd-x86_64-unknown-linux-gnu',
  ];
  assert.ok(nativeExecutables.length >= 1 && nativeExecutables.length <= supportedExecutables.length);
  assert.ok(nativeExecutables.every((name) => supportedExecutables.includes(name)));
  if (nativeExecutables.length === supportedExecutables.length) {
    assert.deepEqual(nativeExecutables, supportedExecutables);
  }
  const configDir = path.join(tempRoot, 'global-config');
  const invoke = (args, cwd = consumer) =>
    run('npm', ['exec', '--yes', '--', 'friladd', ...args], cwd, {
      FRILADD_CONFIG_DIR: configDir,
    });

  const packageVersion = packedPackage.version;
  const version = invoke(['--version']);
  assert.equal(version.status, 0, version.stderr);
  assert.equal(version.stdout.trim(), `friladd ${packageVersion}`);

  const help = invoke(['--help']);
  assert.equal(help.status, 0, help.stderr);
  assert.match(help.stdout, /Usage: friladd <COMMAND>/);
  assert.match(help.stdout, /Distribute selected source files with optional lifecycle management/);
  const unknown = invoke(['not-a-command']);
  assert.equal(unknown.status, 2, unknown.stderr);
  assert.equal(unknown.stdout, '');
  assert.match(unknown.stderr, /unrecognized subcommand/i);

  const commands = [
    ['registry', 'add'], ['registry', 'list'], ['registry', 'default'],
    ['registry', 'remove'], ['registry', 'verify'], ['list'], ['search'],
    ['info'], ['add'], ['installed'], ['status'], ['update'], ['remove'],
    ['restore'], ['doctor'],
  ];
  for (const commandArgs of commands) {
    const result = invoke([...commandArgs, '--help']);
    assert.equal(result.status, 0, `friladd ${commandArgs.join(' ')}: ${result.stderr}`);
    assert.match(result.stdout, /Usage: friladd\b/);
  }

  const npxLocalVersion = run('npx', ['friladd', '--version'], consumer, {
    FRILADD_CONFIG_DIR: configDir,
  });
  assert.equal(npxLocalVersion.status, 0, npxLocalVersion.stderr);
  assert.equal(npxLocalVersion.stdout.trim(), `friladd ${packageVersion}`);

  const npxHelp = run('npx', ['friladd', '--help'], consumer, {
    FRILADD_CONFIG_DIR: configDir,
  });
  assert.equal(npxHelp.status, 0, `${npxHelp.stdout}\n${npxHelp.stderr}`);
  assert.match(npxHelp.stdout, /Usage: friladd <COMMAND>/);
  const npmExecHelp = run(
    'npm', ['exec', '--yes', '--package=friladd', '--', 'friladd', '--help'],
    consumer,
    { FRILADD_CONFIG_DIR: configDir },
  );
  assert.equal(npmExecHelp.status, 0, `${npmExecHelp.stdout}\n${npmExecHelp.stderr}`);
  assert.match(npmExecHelp.stdout, /Usage: friladd <COMMAND>/);
  const clean = path.join(tempRoot, 'npx-consumer');
  fs.mkdirSync(clean);
  const packageSpec = pathToFileURL(path.resolve(tarball)).href;
  const npxVersion = run('npx', ['--yes', packageSpec, '--version'], clean, {
    FRILADD_CONFIG_DIR: configDir,
    npm_config_cache: path.join(tempRoot, 'npx-cache'),
    npm_config_update_notifier: 'false',
  });
  assert.equal(npxVersion.status, 0, npxVersion.stderr);
  assert.equal(npxVersion.stdout.trim(), `friladd ${packageVersion}`);
  assert.equal(npxVersion.stderr, '');
  assert.deepEqual(fs.readdirSync(clean), []);

  const pnpmTarball = path.join(os.tmpdir(), `f-${process.pid}.tgz`);
  fs.copyFileSync(path.resolve(tarball), pnpmTarball);
  try {
    const pnpmDlxHelp = run(
      'pnpm', ['dlx', `--package=${pnpmTarball}`, 'friladd', '--help'],
      consumer,
      { FRILADD_CONFIG_DIR: configDir },
    );
    assert.equal(pnpmDlxHelp.status, 0, `${pnpmDlxHelp.stdout}\n${pnpmDlxHelp.stderr}`);
    assert.match(pnpmDlxHelp.stdout, /Usage: friladd <COMMAND>/);
  } finally {
    fs.rmSync(pnpmTarball, { force: true });
  }

  const globalPrefix = path.join(tempRoot, 'global-install');
  const globalInstall = run(
    'npm', ['install', '--global', '--prefix', globalPrefix, '--no-audit', '--no-fund', '--ignore-scripts', path.resolve(tarball)],
    consumer,
  );
  assert.equal(globalInstall.status, 0, `${globalInstall.stdout}\n${globalInstall.stderr}`);
  const globalBin = path.join(globalPrefix, process.platform === 'win32' ? '' : 'bin');
  const globalFriladd = path.join(globalBin, process.platform === 'win32' ? 'friladd.cmd' : 'friladd');
  const globalVersionResult = run(globalFriladd, ['--version'], consumer, { FRILADD_CONFIG_DIR: configDir });
  assert.equal(globalVersionResult.status, 0, `${globalVersionResult.stdout}\n${globalVersionResult.stderr}`);
  assert.equal(globalVersionResult.stdout.trim(), `friladd ${packageVersion}`);
  for (const removedAlias of ['fril', 'frilx', 'fril.cmd', 'frilx.cmd']) {
    assert.equal(fs.existsSync(path.join(globalBin, removedAlias)), false, `${removedAlias} must not exist`);
  }

  const bad = invoke([
    'add',
    'does-not-exist',
    '--registry',
    testRegistry,
  ]);
  assert.notEqual(
    bad.status,
    0,
    'Rust CLI exit status must be forwarded by the npm wrapper',
  );
  assert.match(bad.stderr, /Component not found/);

  const project = path.join(consumer, 'project');
  fs.mkdirSync(project);
  fs.copyFileSync(
    path.join(repoRoot, 'fixtures', 'consumer-project', 'package.json'),
    path.join(project, 'package.json'),
  );
  const add = invoke([
    'add',
    'envelope-reveal',
    '--registry',
    testRegistry,
    '--project',
    project,
  ]);
  assert.equal(add.status, 0, `${add.stdout}\n${add.stderr}`);
  for (const [source, target] of [
    ['EnvelopeReveal.tsx', 'src/components/envelope-reveal/EnvelopeReveal.tsx'],
    [
      'envelope-reveal.css',
      'src/components/envelope-reveal/envelope-reveal.css',
    ],
  ]) {
    assert.deepEqual(
      fs.readFileSync(
        path.join(
          repoRoot,
          'registry',
          'fixtures',
          'envelope-reveal',
          source,
        ),
      ),
      fs.readFileSync(path.join(project, target)),
    );
  }
  assert.deepEqual(fs.readdirSync(project).sort(), ['package.json', 'src']);
  assert.deepEqual(fs.readFileSync(path.join(project, 'package.json')),
    fs.readFileSync(path.join(repoRoot, 'fixtures/consumer-project/package.json')));
  const copied = invoke(['installed', '--project', project, '--json']);
  assert.equal(copied.status, 0, copied.stderr);
  assert.deepEqual(JSON.parse(copied.stdout).data.items, []);

  const npxProject = path.join(consumer, 'npx-project');
  fs.mkdirSync(npxProject);
  const npxCopy = run('npx', ['friladd', 'add', 'envelope-reveal', '--registry', testRegistry, '--project', npxProject], consumer, {
    FRILADD_CONFIG_DIR: configDir,
  });
  assert.equal(npxCopy.status, 0, `${npxCopy.stdout}
${npxCopy.stderr}`);
  assert.deepEqual(fs.readdirSync(npxProject), ['src']);

  const npxManagedProject = path.join(consumer, 'npx-managed-project');
  fs.mkdirSync(npxManagedProject);
  const npxManaged = run('npx', ['friladd', 'add', 'envelope-reveal', '--managed', '--registry', testRegistry, '--project', npxManagedProject], consumer, {
    FRILADD_CONFIG_DIR: configDir,
  });
  assert.equal(npxManaged.status, 0, `${npxManaged.stdout}\n${npxManaged.stderr}`);
  assert.deepEqual(fs.readdirSync(npxManagedProject).sort(), ['.friladd', 'friladd.lock.json', 'src']);

  const managedProject = path.join(consumer, 'managed-project');
  fs.mkdirSync(managedProject);
  const globalManaged = run(globalFriladd, ['add', 'envelope-reveal', '--managed', '--registry', testRegistry, '--project', managedProject], consumer, {
    FRILADD_CONFIG_DIR: configDir,
  });
  assert.equal(globalManaged.status, 0, `${globalManaged.stdout}
${globalManaged.stderr}`);
  assert.deepEqual(fs.readdirSync(managedProject).sort(), ['.friladd', 'friladd.lock.json', 'src']);
  const installedManaged = invoke(['installed', '--project', managedProject, '--json']);
  assert.equal(installedManaged.status, 0, installedManaged.stderr);
  assert.equal(JSON.parse(installedManaged.stdout).data.items.length, 1);
  const statusManaged = invoke(['status', '--project', managedProject, '--json']);
  assert.equal(statusManaged.status, 0, statusManaged.stderr);
  assert.equal(JSON.parse(statusManaged.stdout).data.counts.unchanged, 2);
  const removeManaged = invoke(['remove', 'envelope-reveal', '--project', managedProject]);
  assert.equal(removeManaged.status, 0, `${removeManaged.stdout}\n${removeManaged.stderr}`);
  const addManaged = invoke([
    'add', 'envelope-reveal', '--managed', '--registry', testRegistry, '--project', managedProject,
  ]);
  assert.equal(addManaged.status, 0, `${addManaged.stdout}\n${addManaged.stderr}`);
  const firstManagedFile = path.join(managedProject, 'src/components/envelope-reveal/EnvelopeReveal.tsx');
  fs.unlinkSync(firstManagedFile);
  const restoreManaged = invoke(['restore', 'envelope-reveal', '--project', managedProject]);
  assert.equal(restoreManaged.status, 0, `${restoreManaged.stdout}\n${restoreManaged.stderr}`);
  assert.equal(fs.readFileSync(firstManagedFile, 'utf8'), fs.readFileSync(path.join(repoRoot, 'registry/fixtures/envelope-reveal/EnvelopeReveal.tsx'), 'utf8'));
  const finalStatus = invoke(['status', '--project', managedProject, '--json']);
  assert.equal(finalStatus.status, 0, finalStatus.stderr);
  assert.equal(JSON.parse(finalStatus.stdout).data.counts.unchanged, 2);
  const removeFinal = invoke(['remove', 'envelope-reveal', '--project', managedProject]);
  assert.equal(removeFinal.status, 0, `${removeFinal.stdout}\n${removeFinal.stderr}`);

  const makeV2Registry = (directory, version, content) => {
    fs.mkdirSync(directory, { recursive: true });
    const bytes = Buffer.from(content);
    fs.writeFileSync(path.join(directory, 'source.txt'), bytes);
    const manifest = {
      schemaVersion: 2,
      id: 'example.v2-update',
      name: 'v2-update',
      items: [{
        id: 'sample',
        version,
        kind: 'component',
        description: `V2 update fixture ${version}`,
        files: [{
          source: 'source.txt',
          target: 'v2-update.txt',
          sha256: crypto.createHash('sha256').update(bytes).digest('hex'),
          size: bytes.length,
        }],
      }],
    };
    const filename = path.join(directory, 'registry.json');
    fs.writeFileSync(filename, JSON.stringify(manifest));
    return filename;
  };
  const v2RegistryOne = makeV2Registry(path.join(consumer, 'v2-one'), '1.0.0', 'one');
  const v2RegistryTwo = makeV2Registry(path.join(consumer, 'v2-two'), '2.0.0', 'two');
  const v2Project = path.join(consumer, 'v2-project');
  fs.mkdirSync(v2Project);
  const v2Add = invoke(['add', 'sample', '--managed', '--registry', v2RegistryOne, '--project', v2Project]);
  assert.equal(v2Add.status, 0, `${v2Add.stdout}\n${v2Add.stderr}`);
  const v2Update = invoke(['update', 'sample', '--registry', v2RegistryTwo, '--project', v2Project]);
  assert.equal(v2Update.status, 0, `${v2Update.stdout}\n${v2Update.stderr}`);
  assert.equal(fs.readFileSync(path.join(v2Project, 'v2-update.txt'), 'utf8'), 'two');
  const v2Status = invoke(['status', 'sample', '--project', v2Project, '--json']);
  assert.equal(v2Status.status, 0, v2Status.stderr);
  assert.equal(JSON.parse(v2Status.stdout).data.counts.unchanged, 1);
  const v2Remove = invoke(['remove', 'sample', '--project', v2Project]);
  assert.equal(v2Remove.status, 0, `${v2Remove.stdout}\n${v2Remove.stderr}`);

  const makeRegistry = (directory, entries) => {
    fs.mkdirSync(directory, { recursive: true });
    const items = entries.map(({ name, content, target }) => {
      const source = `${name}.txt`;
      const bytes = Buffer.from(content);
      fs.writeFileSync(path.join(directory, source), bytes);
      return {
        name,
        description: `Smoke fixture for ${name}`,
        files: [{
          source,
          target,
          sha256: crypto.createHash('sha256').update(bytes).digest('hex'),
        }],
      };
    });
    fs.writeFileSync(
      path.join(directory, 'registry.json'),
      JSON.stringify({ schemaVersion: 1, name: path.basename(directory), items }),
    );
    return path.join(directory, 'registry.json');
  };
  const registryA = makeRegistry(path.join(consumer, 'registry-a'), [
    { name: 'button', content: 'button-from-a', target: 'button.txt' },
    { name: 'after-switch', content: 'default-from-a', target: 'after-switch.txt' },
    { name: 'choice', content: 'choice-from-global', target: 'choice.txt' },
  ]);
  const registryB = makeRegistry(path.join(consumer, 'registry-b'), [
    { name: 'envelope-reveal', content: 'envelope-from-b', target: 'envelope.txt' },
    { name: 'after-switch', content: 'default-from-b', target: 'after-switch.txt' },
    { name: 'choice', content: 'choice-from-project', target: 'choice.txt' },
  ]);
  const binaryBytes = Buffer.from([0x67, 0x6c, 0x54, 0x46, 0x00, 0xff, 0x80, 0x0d, 0x0a]);
  const binaryRegistry = makeRegistry(path.join(tempRoot, 'binary-provider'), [
    { name: 'binary', content: binaryBytes, target: 'assets/binary.glb' },
  ]);
  const binaryProject = path.join(tempRoot, 'binary-consumer');
  fs.mkdirSync(binaryProject);
  const verifyBinary = () =>
    invoke(['registry', 'verify', '--registry', binaryRegistry, '--project', binaryProject]);
  const verified = verifyBinary();
  assert.equal(verified.status, 0, verified.stderr);
  assert.match(verified.stdout, /Verified registry binary-provider: 1 item\(s\), 1 file\(s\)\./);
  assert.deepEqual(fs.readdirSync(binaryProject), []);

  const binaryAdd = invoke(['add', 'binary', '--registry', binaryRegistry, '--project', binaryProject]);
  assert.equal(binaryAdd.status, 0, binaryAdd.stderr);
  const binaryTarget = path.join(binaryProject, 'assets', 'binary.glb');
  assert.deepEqual(fs.readFileSync(binaryTarget), binaryBytes);

  const binarySource = path.join(path.dirname(binaryRegistry), 'binary.txt');
  fs.writeFileSync(binarySource, Buffer.alloc(binaryBytes.length));
  const changed = verifyBinary();
  assert.equal(changed.status, 2, changed.stderr);
  assert.match(changed.stderr, /SHA-256 mismatch/);
  fs.unlinkSync(binarySource);
  const missing = verifyBinary();
  assert.equal(missing.status, 2, missing.stderr);
  assert.match(missing.stderr, /binary\.txt/);
  assert.deepEqual(fs.readFileSync(binaryTarget), binaryBytes);

  for (const [alias, manifest, isDefault] of [
    ['registry-a', registryA, true],
    ['registry-b', registryB, false],
    ['shadow', registryA, false],
  ]) {
    const result = invoke([
      'registry', 'add', alias, manifest, '--global', ...(isDefault ? ['--default'] : []),
    ]);
    assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
  }
  const globalList = invoke(['registry', 'list', '--global']);
  assert.equal(globalList.status, 0, globalList.stderr);
  assert.match(globalList.stdout, /registry-a.*global.*default/s);
  const registryJson = invoke(['registry', 'list', '--global', '--json']);
  assert.equal(registryJson.status, 0, registryJson.stderr);

  const defaultProject = path.join(consumer, 'default-project');
  fs.mkdirSync(defaultProject);
  const defaultInstall = invoke(['add', 'button', '--project', defaultProject]);
  assert.equal(defaultInstall.status, 0, `${defaultInstall.stdout}\n${defaultInstall.stderr}`);
  assert.equal(fs.readFileSync(path.join(defaultProject, 'button.txt'), 'utf8'), 'button-from-a');

  const qualifiedProject = path.join(consumer, 'qualified-project');
  fs.mkdirSync(qualifiedProject);
  const qualifiedInstall = invoke(['add', 'registry-b/envelope-reveal', '--project', qualifiedProject]);
  assert.equal(qualifiedInstall.status, 0, `${qualifiedInstall.stdout}\n${qualifiedInstall.stderr}`);
  assert.equal(fs.readFileSync(path.join(qualifiedProject, 'envelope.txt'), 'utf8'), 'envelope-from-b');

  const shadowProject = path.join(consumer, 'shadow-project');
  fs.mkdirSync(shadowProject);
  const projectRegister = invoke(['registry', 'add', 'shadow', registryB, '--default'], shadowProject);
  assert.equal(projectRegister.status, 0, `${projectRegister.stdout}\n${projectRegister.stderr}`);
  const shadowInstall = invoke(['add', 'shadow/choice'], shadowProject);
  assert.equal(shadowInstall.status, 0, `${shadowInstall.stdout}\n${shadowInstall.stderr}`);
  assert.equal(fs.readFileSync(path.join(shadowProject, 'choice.txt'), 'utf8'), 'choice-from-project');
  const projectDefaultInstall = invoke(['add', 'after-switch'], shadowProject);
  assert.equal(projectDefaultInstall.status, 0, `${projectDefaultInstall.stdout}\n${projectDefaultInstall.stderr}`);
  assert.equal(fs.readFileSync(path.join(shadowProject, 'after-switch.txt'), 'utf8'), 'default-from-b');

  const switched = invoke(['registry', 'default', 'registry-b', '--global']);
  assert.equal(switched.status, 0, `${switched.stdout}\n${switched.stderr}`);
  const switchedProject = path.join(consumer, 'switched-project');
  fs.mkdirSync(switchedProject);
  const switchedInstall = invoke(['add', 'after-switch', '--project', switchedProject]);
  assert.equal(switchedInstall.status, 0, `${switchedInstall.stdout}\n${switchedInstall.stderr}`);
  assert.equal(fs.readFileSync(path.join(switchedProject, 'after-switch.txt'), 'utf8'), 'default-from-b');

  const removed = invoke(['registry', 'remove', 'registry-b', '--global']);
  assert.equal(removed.status, 0, `${removed.stdout}\n${removed.stderr}`);
  assert.match(removed.stdout, /cleared its default/);
  const removedAlias = invoke(['add', 'envelope-reveal', '--registry', 'registry-b', '--project', path.join(consumer, 'removed-project')]);
  assert.notEqual(removedAlias.status, 0);
  assert.notEqual(removedAlias.stderr, '');

  const legacyDir = path.join(consumer, 'legacy');
  fs.mkdirSync(legacyDir);
  const legacyBytes = Buffer.from('legacy path content');
  const legacyHash = crypto.createHash('sha256').update(legacyBytes).digest('hex');
  fs.writeFileSync(path.join(legacyDir, 'source.txt'), legacyBytes);
  fs.writeFileSync(path.join(legacyDir, 'registry.json'), JSON.stringify({
    schemaVersion: 1,
    name: 'legacy-local',
    items: [{ name: 'sample', description: 'Legacy explicit path', files: [{ source: 'source.txt', target: 'legacy.txt', sha256: legacyHash }] }],
  }));
  const legacyList = invoke(['list', '--registry', 'registry.json'], legacyDir);
  assert.equal(legacyList.status, 0, `${legacyList.stdout}\n${legacyList.stderr}`);
  const legacyProject = path.join(legacyDir, 'project');
  fs.mkdirSync(legacyProject);
  const legacyInstall = invoke(['add', 'sample', '--registry', 'registry.json', '--project', legacyProject], legacyDir);
  assert.equal(legacyInstall.status, 0, `${legacyInstall.stdout}\n${legacyInstall.stderr}`);
  assert.deepEqual(fs.readFileSync(path.join(legacyProject, 'legacy.txt')), legacyBytes);

  const remoteRegistry = process.env.FRILADD_REMOTE_REGISTRY_URL;
  if (remoteRegistry) {
    const remoteProject = path.join(consumer, 'remote-project');
    fs.mkdirSync(remoteProject);
    const remoteVerify = invoke([
      'registry', 'verify', '--registry', remoteRegistry, '--project', remoteProject,
    ]);
    assert.equal(remoteVerify.status, 0, remoteVerify.stderr);
    assert.match(remoteVerify.stdout, /Verified registry /);
    assert.deepEqual(fs.readdirSync(remoteProject), []);
    const remoteAdd = invoke([
      'add',
      'envelope-reveal',
      '--registry',
      remoteRegistry,
      '--project',
      remoteProject,
    ]);
    assert.equal(
      remoteAdd.status,
      0,
      `${remoteAdd.stdout}\n${remoteAdd.stderr}`,
    );
    for (const [source, target] of [
      [
        'EnvelopeReveal.tsx',
        'src/components/envelope-reveal/EnvelopeReveal.tsx',
      ],
      [
        'envelope-reveal.css',
        'src/components/envelope-reveal/envelope-reveal.css',
      ],
    ]) {
      assert.deepEqual(
        fs.readFileSync(
          path.join(
            repoRoot,
            'registry',
            'fixtures',
            'envelope-reveal',
            source,
          ),
        ),
        fs.readFileSync(path.join(remoteProject, target)),
      );
    }
  }
  const remoteResult = remoteRegistry ? ', HTTPS verify and install' : '';
  console.log(
    `npm consumer smoke test passed: help/version, argument and exit-code forwarding, local install, binary verification and byte identity${remoteResult}`,
  );
} finally {
  fs.rmSync(tempRoot, { recursive: true, force: true });
}
