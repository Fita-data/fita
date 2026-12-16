
using namespace System.Management.Automation
using namespace System.Management.Automation.Language

Register-ArgumentCompleter -Native -CommandName 'fita' -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    $commandElements = $commandAst.CommandElements
    $command = @(
        'fita'
        for ($i = 1; $i -lt $commandElements.Count; $i++) {
            $element = $commandElements[$i]
            if ($element -isnot [StringConstantExpressionAst] -or
                $element.StringConstantType -ne [StringConstantType]::BareWord -or
                $element.Value.StartsWith('-') -or
                $element.Value -eq $wordToComplete) {
                break
        }
        $element.Value
    }) -join ';'

    $completions = @(switch ($command) {
        'fita' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Create a new project folder')
            [CompletionResult]::new('validate', 'validate', [CompletionResultType]::ParameterValue, 'Check that a project is valid without running it')
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Read, normalize, match and build golden records for one domain')
            [CompletionResult]::new('review', 'review', [CompletionResultType]::ParameterValue, 'Review the pairs the rules left for a person, one at a time, or list, accept and reject them')
            [CompletionResult]::new('export', 'export', [CompletionResultType]::ParameterValue, 'Write the golden records of a domain as CSV, JSON, Parquet, Excel or tables for dbt')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain a golden record, a pair of records or one record, from the last run')
            [CompletionResult]::new('diagnose', 'diagnose', [CompletionResultType]::ParameterValue, 'Write a data quality report of the last run: duplicates, shared bank accounts, filler tax ids, empty fields and more')
            [CompletionResult]::new('mcp', 'mcp', [CompletionResultType]::ParameterValue, 'Serve the golden records of the project to AI agents over MCP (stdio, read only)')
            [CompletionResult]::new('sources', 'sources', [CompletionResultType]::ParameterValue, 'Work with the sources of a project')
            [CompletionResult]::new('schema', 'schema', [CompletionResultType]::ParameterValue, 'Write the JSON Schema of every kind of project file')
            [CompletionResult]::new('completions', 'completions', [CompletionResultType]::ParameterValue, 'Print the shell completion script of fita')
            [CompletionResult]::new('version', 'version', [CompletionResultType]::ParameterValue, 'Print the version of fita, its build and its bundled packs')
            [CompletionResult]::new('docs-cli', 'docs-cli', [CompletionResultType]::ParameterValue, 'Write the reference of every command as Markdown, one file each')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'fita;init' {
            [CompletionResult]::new('--pack', '--pack', [CompletionResultType]::ParameterName, 'Country pack to copy into the project and list in fita.yaml, such as `es`. Repeat it for several. Without it, the only bundled pack is used')
            [CompletionResult]::new('--from', '--from', [CompletionResultType]::ParameterName, 'A file (.csv, .tsv, .txt, .xlsx, .xlsm, .xls, .ods) or a postgres:// URL with ?table=schema.table or ?query=… to make a source of, with a suggested mapping. Repeat it for several')
            [CompletionResult]::new('--domain', '--domain', [CompletionResultType]::ParameterName, 'Domain to create, such as customers or suppliers')
            [CompletionResult]::new('--name', '--name', [CompletionResultType]::ParameterName, 'Name of the project. The folder name when left out')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--demo', '--demo', [CompletionResultType]::ParameterName, 'Fill the project with the demo: a customers domain and two CSV sources with synthetic data')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Use the suggested mapping without asking')
            [CompletionResult]::new('--no-copy', '--no-copy', [CompletionResultType]::ParameterName, 'Read the files of --from where they are instead of copying them into data/')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;validate' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--offline', '--offline', [CompletionResultType]::ParameterName, 'Do not open the sources or connect to databases; a variable not set is then a warning')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;run' {
            [CompletionResult]::new('--threads', '--threads', [CompletionResultType]::ParameterName, 'Threads to use. By default one per core. The result is the same with any number')
            [CompletionResult]::new('--fail-on', '--fail-on', [CompletionResultType]::ParameterName, 'Exit with status 3 when the run finishes with pairs waiting for review, warnings, or conflicts between rules. Repeat it for several. For CI')
            [CompletionResult]::new('--source', '--source', [CompletionResultType]::ParameterName, 'Read only this source of the domain, to try something out. Repeat it for several. The result is saved as usual and says what it left out')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--reset-ids', '--reset-ids', [CompletionResultType]::ParameterName, 'Forget the golden record ids of earlier runs and number them again from 1. Ids kept in other systems stop matching. Asks first in a terminal')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Do not ask before --reset-ids. Needed for it outside a terminal')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;review' {
            [CompletionResult]::new('--order', '--order', [CompletionResultType]::ParameterName, 'Order of the pairs')
            [CompletionResult]::new('--mask-personal', '--mask-personal', [CompletionResultType]::ParameterName, 'Mask personal values; --mask-personal=false shows them from the start. m switches on screen')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--rerun', '--rerun', [CompletionResultType]::ParameterName, 'Run the domain when the session ends, to apply the decisions')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List the pairs waiting for review, with the values of both records')
            [CompletionResult]::new('accept', 'accept', [CompletionResultType]::ParameterValue, 'Accept a pair: its two records go in the same golden record on the next run, whatever the rules say')
            [CompletionResult]::new('reject', 'reject', [CompletionResultType]::ParameterValue, 'Reject a pair: its two records never go in the same golden record, not even through other records, whatever the rules say')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'fita;review;list' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;review;accept' {
            [CompletionResult]::new('--left', '--left', [CompletionResultType]::ParameterName, 'One record of the pair, written source/id, such as billing/7')
            [CompletionResult]::new('--right', '--right', [CompletionResultType]::ParameterName, 'The other record of the pair, such as crm/C-12')
            [CompletionResult]::new('--note', '--note', [CompletionResultType]::ParameterName, 'Why, kept with the decision in the decisions file of the domain')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;review;reject' {
            [CompletionResult]::new('--left', '--left', [CompletionResultType]::ParameterName, 'One record of the pair, written source/id, such as billing/7')
            [CompletionResult]::new('--right', '--right', [CompletionResultType]::ParameterName, 'The other record of the pair, such as crm/C-12')
            [CompletionResult]::new('--note', '--note', [CompletionResultType]::ParameterName, 'Why, kept with the decision in the decisions file of the domain')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;review;help' {
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List the pairs waiting for review, with the values of both records')
            [CompletionResult]::new('accept', 'accept', [CompletionResultType]::ParameterValue, 'Accept a pair: its two records go in the same golden record on the next run, whatever the rules say')
            [CompletionResult]::new('reject', 'reject', [CompletionResultType]::ParameterValue, 'Reject a pair: its two records never go in the same golden record, not even through other records, whatever the rules say')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'fita;review;help;list' {
            break
        }
        'fita;review;help;accept' {
            break
        }
        'fita;review;help;reject' {
            break
        }
        'fita;review;help;help' {
            break
        }
        'fita;export' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Data format')
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'File to write; a folder for dbt. Without it csv, json and jsonl go to stdout')
            [CompletionResult]::new('--include', '--include', [CompletionResultType]::ParameterName, 'Also write these. Repeat it for more. csv, json and jsonl always have members and links, and json and jsonl provenance; parquet and xlsx write each one as another file or sheet')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--mask-personal', '--mask-personal', [CompletionResultType]::ParameterName, 'Mask the values of personal attributes, such as a***@e***.example, to share the file')
            [CompletionResult]::new('--csv', '--csv', [CompletionResultType]::ParameterName, 'With --format dbt, also write each table as CSV, to load it into a database')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;explain' {
            [CompletionResult]::new('--left', '--left', [CompletionResultType]::ParameterName, 'One record of a pair, as source/id')
            [CompletionResult]::new('--right', '--right', [CompletionResultType]::ParameterName, 'The other record of the pair, as source/id')
            [CompletionResult]::new('--record', '--record', [CompletionResultType]::ParameterName, 'One record, as source/id')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--mask-personal', '--mask-personal', [CompletionResultType]::ParameterName, 'Mask the values of personal attributes, to share the explanation')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;diagnose' {
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'HTML file to write. By default .fita/<domain>/report.html')
            [CompletionResult]::new('--json', '--json', [CompletionResultType]::ParameterName, 'Also write the diagnosis as JSON to this file')
            [CompletionResult]::new('--fail-on', '--fail-on', [CompletionResultType]::ParameterName, 'Exit with status 3 when there is a finding of this severity or a worse one. For data checks in CI')
            [CompletionResult]::new('--lang', '--lang', [CompletionResultType]::ParameterName, 'Language of the report. By default Spanish when LANG starts with es, else English')
            [CompletionResult]::new('--top', '--top', [CompletionResultType]::ParameterName, 'Examples kept per finding')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--open', '--open', [CompletionResultType]::ParameterName, 'Open the report in the browser')
            [CompletionResult]::new('--mask-personal', '--mask-personal', [CompletionResultType]::ParameterName, 'Mask personal values everywhere in the report, to share it')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;mcp' {
            [CompletionResult]::new('--domain', '--domain', [CompletionResultType]::ParameterName, 'Serve only this domain; repeat it for more. All by default')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--allow-personal', '--allow-personal', [CompletionResultType]::ParameterName, 'Send values of personal attributes as they are, not masked')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;sources' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('grant', 'grant', [CompletionResultType]::ParameterValue, 'Print the SQL that creates a read-only database role for fita. fita does not run it')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Add a source from a file or a PostgreSQL URL, with a suggested mapping')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List the sources of the project, with what their last run read')
            [CompletionResult]::new('test', 'test', [CompletionResultType]::ParameterValue, 'Read the first rows of a source and show what normalization makes of them, without writing anything')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'fita;sources;grant' {
            [CompletionResult]::new('--engine', '--engine', [CompletionResultType]::ParameterName, 'Database engine')
            [CompletionResult]::new('--role', '--role', [CompletionResultType]::ParameterName, 'Name of the role to create, such as fita_reader')
            [CompletionResult]::new('--database', '--database', [CompletionResultType]::ParameterName, 'Database the role connects to. Without it, the one the SQL runs in')
            [CompletionResult]::new('--schema', '--schema', [CompletionResultType]::ParameterName, 'Schema whose tables the role reads, public by default. Repeat it for several')
            [CompletionResult]::new('--table', '--table', [CompletionResultType]::ParameterName, 'Table the role reads, as table or schema.table. Repeat it for several. Without it, every table of the schemas')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;sources;add' {
            [CompletionResult]::new('--name', '--name', [CompletionResultType]::ParameterName, 'Name of the source. The file name or table in snake_case when left out')
            [CompletionResult]::new('--domain', '--domain', [CompletionResultType]::ParameterName, 'Domain of the source. The only domain when left out; a new name creates the domain')
            [CompletionResult]::new('--key', '--key', [CompletionResultType]::ParameterName, 'Column with the id of each record, instead of the suggested one')
            [CompletionResult]::new('--sheet', '--sheet', [CompletionResultType]::ParameterName, 'Sheet of a workbook to read. The first sheet with data when left out')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--no-copy', '--no-copy', [CompletionResultType]::ParameterName, 'Read the file where it is instead of copying it into data/')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Use the suggested mapping without asking')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;sources;list' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;sources;test' {
            [CompletionResult]::new('--rows', '--rows', [CompletionResultType]::ParameterName, 'Rows to read')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('--show-personal', '--show-personal', [CompletionResultType]::ParameterName, 'Show personal values as they are, not masked')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;sources;help' {
            [CompletionResult]::new('grant', 'grant', [CompletionResultType]::ParameterValue, 'Print the SQL that creates a read-only database role for fita. fita does not run it')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Add a source from a file or a PostgreSQL URL, with a suggested mapping')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List the sources of the project, with what their last run read')
            [CompletionResult]::new('test', 'test', [CompletionResultType]::ParameterValue, 'Read the first rows of a source and show what normalization makes of them, without writing anything')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'fita;sources;help;grant' {
            break
        }
        'fita;sources;help;add' {
            break
        }
        'fita;sources;help;list' {
            break
        }
        'fita;sources;help;test' {
            break
        }
        'fita;sources;help;help' {
            break
        }
        'fita;schema' {
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'Folder to write the schemas to, one file per kind of project file')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;completions' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;version' {
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;docs-cli' {
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'Folder to write the Markdown files to')
            [CompletionResult]::new('--project', '--project', [CompletionResultType]::ParameterName, 'Project folder. Without it, the current folder if it has a fita.yaml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Format of the messages printed by the command')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'No progress or informative messages on stderr. Errors still show')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            break
        }
        'fita;help' {
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Create a new project folder')
            [CompletionResult]::new('validate', 'validate', [CompletionResultType]::ParameterValue, 'Check that a project is valid without running it')
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Read, normalize, match and build golden records for one domain')
            [CompletionResult]::new('review', 'review', [CompletionResultType]::ParameterValue, 'Review the pairs the rules left for a person, one at a time, or list, accept and reject them')
            [CompletionResult]::new('export', 'export', [CompletionResultType]::ParameterValue, 'Write the golden records of a domain as CSV, JSON, Parquet, Excel or tables for dbt')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain a golden record, a pair of records or one record, from the last run')
            [CompletionResult]::new('diagnose', 'diagnose', [CompletionResultType]::ParameterValue, 'Write a data quality report of the last run: duplicates, shared bank accounts, filler tax ids, empty fields and more')
            [CompletionResult]::new('mcp', 'mcp', [CompletionResultType]::ParameterValue, 'Serve the golden records of the project to AI agents over MCP (stdio, read only)')
            [CompletionResult]::new('sources', 'sources', [CompletionResultType]::ParameterValue, 'Work with the sources of a project')
            [CompletionResult]::new('schema', 'schema', [CompletionResultType]::ParameterValue, 'Write the JSON Schema of every kind of project file')
            [CompletionResult]::new('completions', 'completions', [CompletionResultType]::ParameterValue, 'Print the shell completion script of fita')
            [CompletionResult]::new('version', 'version', [CompletionResultType]::ParameterValue, 'Print the version of fita, its build and its bundled packs')
            [CompletionResult]::new('docs-cli', 'docs-cli', [CompletionResultType]::ParameterValue, 'Write the reference of every command as Markdown, one file each')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'fita;help;init' {
            break
        }
        'fita;help;validate' {
            break
        }
        'fita;help;run' {
            break
        }
        'fita;help;review' {
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List the pairs waiting for review, with the values of both records')
            [CompletionResult]::new('accept', 'accept', [CompletionResultType]::ParameterValue, 'Accept a pair: its two records go in the same golden record on the next run, whatever the rules say')
            [CompletionResult]::new('reject', 'reject', [CompletionResultType]::ParameterValue, 'Reject a pair: its two records never go in the same golden record, not even through other records, whatever the rules say')
            break
        }
        'fita;help;review;list' {
            break
        }
        'fita;help;review;accept' {
            break
        }
        'fita;help;review;reject' {
            break
        }
        'fita;help;export' {
            break
        }
        'fita;help;explain' {
            break
        }
        'fita;help;diagnose' {
            break
        }
        'fita;help;mcp' {
            break
        }
        'fita;help;sources' {
            [CompletionResult]::new('grant', 'grant', [CompletionResultType]::ParameterValue, 'Print the SQL that creates a read-only database role for fita. fita does not run it')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Add a source from a file or a PostgreSQL URL, with a suggested mapping')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List the sources of the project, with what their last run read')
            [CompletionResult]::new('test', 'test', [CompletionResultType]::ParameterValue, 'Read the first rows of a source and show what normalization makes of them, without writing anything')
            break
        }
        'fita;help;sources;grant' {
            break
        }
        'fita;help;sources;add' {
            break
        }
        'fita;help;sources;list' {
            break
        }
        'fita;help;sources;test' {
            break
        }
        'fita;help;schema' {
            break
        }
        'fita;help;completions' {
            break
        }
        'fita;help;version' {
            break
        }
        'fita;help;docs-cli' {
            break
        }
        'fita;help;help' {
            break
        }
    })

    $completions.Where{ $_.CompletionText -like "$wordToComplete*" } |
        Sort-Object -Property ListItemText
}
