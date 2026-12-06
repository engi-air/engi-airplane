"""Static CLI extraction tests: target code is only parsed, never executed."""
import runpy
import unittest
from pathlib import Path

parser = runpy.run_path(str(Path(__file__).parents[1] / "src/app/script_options.py"))


class ScriptOptionsTests(unittest.TestCase):
    def test_argparse_options_and_subcommands(self):
        schema = parser["python_options"]('''
import argparse
p = argparse.ArgumentParser()
p.add_argument('-v', '--verbose', action='store_true', help='More output')
p.add_argument('--mode', choices=['fast', 'safe'], default='safe')
s = p.add_subparsers(required=True)
run = s.add_parser('run', help='Run checks')
run.add_argument('file')
run.add_argument('--count', type=int, required=True)
''')
        self.assertTrue(schema['commandRequired'])
        self.assertEqual(schema['commands'][0]['path'], ['run'])
        verbose, mode, file, count = schema['options']
        self.assertEqual(verbose['flags'], ['-v', '--verbose'])
        self.assertFalse(verbose['takesValue'])
        self.assertEqual(mode['choices'], ['fast', 'safe'])
        self.assertEqual(mode['defaultValue'], 'safe')
        self.assertEqual(file['command'], ['run'])
        self.assertTrue(file['required'])
        self.assertEqual(count['valueType'], 'int')

    def test_groups_multiple_and_boolean(self):
        schema = parser['python_options']('''
import argparse
p = argparse.ArgumentParser()
g = p.add_mutually_exclusive_group(required=True)
g.add_argument('--one', action='store_true')
g.add_argument('--two', action='store_true')
p.add_argument('--tag', action='append')
p.add_argument('--cache', action=argparse.BooleanOptionalAction, default=True)
p.add_argument('files', nargs='+')
''')
        self.assertEqual(schema['options'][0]['exclusive'], schema['requiredGroups'][0]['id'])
        self.assertTrue(schema['options'][2]['repeat'])
        self.assertEqual(schema['options'][3]['negativeFlag'], '--no-cache')
        self.assertIsNone(schema['options'][4]['maxValues'])

    def test_shell_getopts_case_and_commands(self):
        schema = parser['shell_options']('''
while getopts ':vo:' opt; do
  case "$opt" in
    v) verbose=1 ;;
    o) output="$OPTARG" ;;
  esac
done
case "$1" in
  --output|-o) output="$2"; shift 2 ;;
  --force) force=1 ;;
esac
''')
        output = next(option for option in schema['options'] if '--output' in option['flags'])
        self.assertEqual(set(output['flags']), {'-o', '--output'})
        self.assertTrue(output['takesValue'])
        commands = parser['shell_options']('case "$1" in\n start|stop) echo ok ;;\nesac')
        self.assertEqual([command['path'] for command in commands['commands']], [['start'], ['stop']])

    def test_shared_shell_case_arms_keep_independent_long_options(self):
        schema = parser['shell_options']('''case "$1" in
  --upload) upload=true; shift ;;
  --build-number|--build-name)
    build_args+=("$1" "$2")
    shift 2
    ;;
  --apple-id|--password-keychain)
    if [[ "$1" == --apple-id ]]; then
      apple_id=$2
    else
      password_keychain=$2
    fi
    shift 2
    ;;
  -h|--help) usage; exit 0 ;;
esac
''')
        self.assertEqual([option['flags'] for option in schema['options']], [
            ['--upload'], ['--build-number'], ['--build-name'],
            ['--apple-id'], ['--password-keychain'], ['-h', '--help'],
        ])
        self.assertEqual([option['takesValue'] for option in schema['options']],
                         [False, True, True, True, True, False])
        self.assertEqual(len({option['id'] for option in schema['options']}), 6)

    def test_shell_option_ids_survive_unrelated_option_insertions(self):
        body = 'case "$1" in\n --name) value="$2"; shift 2 ;;\nesac'
        original = parser['shell_options'](body)['options'][0]
        updated = parser['shell_options'](body.replace(' --name)', ' --flag) enabled=true ;;\n --name)'))['options'][1]
        self.assertEqual(original['id'], updated['id'])
        self.assertEqual(original['id'], 'flag:--name')

    def test_examples_are_not_python_declarations_and_dynamic_argv_has_manual_input(self):
        schema = parser['python_options']('''"""p.add_argument('--example')"""\nimport sys\nraise RuntimeError('must never execute')\nprint(sys.argv)''')
        self.assertEqual(schema['options'], [])
        self.assertTrue(schema['hasArguments'])
        shell = parser['shell_options']('# getopts "abc" opt\nif [[ "${1:-}" == "--help" ]]; then echo help; fi\necho "--not-a-script-flag"')
        self.assertEqual([option['flags'] for option in shell['options']], [['--help']])


    def test_documented_wrapper_flags_are_attached_to_the_exact_script(self):
        schema = parser['shell_options']('exec flutter run -d macos "$@"')
        documents = [('README.md', "Run `./scripts/run-macos.sh --release`.\n"
                      "Other command: `flutter run --profile`.\n"
                      "Other script: `./scripts/other.sh --danger`.\n"
                      "Pipeline: `./scripts/run-macos.sh --debug && flutter --version`.\n", False)]
        result = parser['add_documented_options'](schema, 'run-macos.sh', documents)
        self.assertEqual([option['flags'] for option in result['options']], [['--release'], ['--debug']])
        self.assertTrue(all(not option['takesValue'] for option in result['options']))
        self.assertEqual(result['options'][0]['help'], 'Documented in README.md')

    def test_docs_do_not_override_source_argument_types(self):
        schema = parser['python_options']("p.add_argument('--mode', choices=['fast', 'safe'])")
        result = parser['add_documented_options'](schema, 'run.py', [('README.md', '`python3 scripts/run.py --mode fast --output "two words.txt"`', False)])
        self.assertEqual(result['options'][0]['choices'], ['fast', 'safe'])
        self.assertEqual(result['options'][1]['flags'], ['--output'])
        self.assertTrue(result['options'][1]['takesValue'])


if __name__ == '__main__':
    unittest.main()
