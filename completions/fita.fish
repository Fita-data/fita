# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_fita_global_optspecs
    string join \n project= output= q/quiet color= h/help V/version
end

function __fish_fita_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_fita_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_fita_using_subcommand
    set -l cmd (__fish_fita_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c fita -n "__fish_fita_needs_command" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_needs_command" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_needs_command" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_needs_command" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_needs_command" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_needs_command" -s V -l version -d 'Print version'
complete -c fita -n "__fish_fita_needs_command" -f -a "init" -d 'Create a new project folder'
complete -c fita -n "__fish_fita_needs_command" -f -a "validate" -d 'Check that a project is valid without running it'
complete -c fita -n "__fish_fita_needs_command" -f -a "run" -d 'Read, normalize, match and build golden records for one domain'
complete -c fita -n "__fish_fita_needs_command" -f -a "review" -d 'Review the pairs the rules left for a person, one at a time, or list, accept and reject them'
complete -c fita -n "__fish_fita_needs_command" -f -a "export" -d 'Write the golden records of a domain as CSV, JSON, Parquet, Excel or tables for dbt'
complete -c fita -n "__fish_fita_needs_command" -f -a "explain" -d 'Explain a golden record, a pair of records or one record, from the last run'
complete -c fita -n "__fish_fita_needs_command" -f -a "diagnose" -d 'Write a data quality report of the last run: duplicates, shared bank accounts, filler tax ids, empty fields and more'
complete -c fita -n "__fish_fita_needs_command" -f -a "mcp" -d 'Serve the golden records of the project to AI agents over MCP (stdio, read only)'
complete -c fita -n "__fish_fita_needs_command" -f -a "sources" -d 'Work with the sources of a project'
complete -c fita -n "__fish_fita_needs_command" -f -a "schema" -d 'Write the JSON Schema of every kind of project file'
complete -c fita -n "__fish_fita_needs_command" -f -a "completions" -d 'Print the shell completion script of fita'
complete -c fita -n "__fish_fita_needs_command" -f -a "version" -d 'Print the version of fita, its build and its bundled packs'
complete -c fita -n "__fish_fita_needs_command" -f -a "docs-cli" -d 'Write the reference of every command as Markdown, one file each'
complete -c fita -n "__fish_fita_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c fita -n "__fish_fita_using_subcommand init" -l pack -d 'Country pack to copy into the project and list in fita.yaml, such as `es`. Repeat it for several. Without it, the only bundled pack is used' -r
complete -c fita -n "__fish_fita_using_subcommand init" -l from -d 'A file (.csv, .tsv, .txt, .xlsx, .xlsm, .xls, .ods) or a postgres:// URL with ?table=schema.table or ?query=… to make a source of, with a suggested mapping. Repeat it for several' -r
complete -c fita -n "__fish_fita_using_subcommand init" -l domain -d 'Domain to create, such as customers or suppliers' -r
complete -c fita -n "__fish_fita_using_subcommand init" -l name -d 'Name of the project. The folder name when left out' -r
complete -c fita -n "__fish_fita_using_subcommand init" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand init" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand init" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand init" -l demo -d 'Fill the project with the demo: a customers domain and two CSV sources with synthetic data'
complete -c fita -n "__fish_fita_using_subcommand init" -l yes -d 'Use the suggested mapping without asking'
complete -c fita -n "__fish_fita_using_subcommand init" -l no-copy -d 'Read the files of --from where they are instead of copying them into data/'
complete -c fita -n "__fish_fita_using_subcommand init" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand init" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand validate" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand validate" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand validate" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand validate" -l offline -d 'Do not open the sources or connect to databases; a variable not set is then a warning'
complete -c fita -n "__fish_fita_using_subcommand validate" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand validate" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand run" -l threads -d 'Threads to use. By default one per core. The result is the same with any number' -r
complete -c fita -n "__fish_fita_using_subcommand run" -l fail-on -d 'Exit with status 3 when the run finishes with pairs waiting for review, warnings, or conflicts between rules. Repeat it for several. For CI' -r -f -a "review\t'Pairs waiting for a person in the review queue'
warnings\t'Warnings: about the project, the sources or their values'
conflicts\t'Pairs a merge rule matched and a never_merge rule kept apart'"
complete -c fita -n "__fish_fita_using_subcommand run" -l source -d 'Read only this source of the domain, to try something out. Repeat it for several. The result is saved as usual and says what it left out' -r
complete -c fita -n "__fish_fita_using_subcommand run" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand run" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand run" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand run" -l reset-ids -d 'Forget the golden record ids of earlier runs and number them again from 1. Ids kept in other systems stop matching. Asks first in a terminal'
complete -c fita -n "__fish_fita_using_subcommand run" -l yes -d 'Do not ask before --reset-ids. Needed for it outside a terminal'
complete -c fita -n "__fish_fita_using_subcommand run" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand run" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -l order -d 'Order of the pairs' -r -f -a "confidence\t'Highest confidence first, then by rule'
rule\t'By rule, then highest confidence'
source\t'By the sources of the two records'"
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -l mask-personal -d 'Mask personal values; --mask-personal=false shows them from the start. m switches on screen' -r -f -a "true\t''
false\t''"
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -l rerun -d 'Run the domain when the session ends, to apply the decisions'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -a "list" -d 'List the pairs waiting for review, with the values of both records'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -a "accept" -d 'Accept a pair: its two records go in the same golden record on the next run, whatever the rules say'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -a "reject" -d 'Reject a pair: its two records never go in the same golden record, not even through other records, whatever the rules say'
complete -c fita -n "__fish_fita_using_subcommand review; and not __fish_seen_subcommand_from list accept reject help" -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from list" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from list" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from list" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from list" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from list" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -l left -d 'One record of the pair, written source/id, such as billing/7' -r
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -l right -d 'The other record of the pair, such as crm/C-12' -r
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -l note -d 'Why, kept with the decision in the decisions file of the domain' -r
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from accept" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -l left -d 'One record of the pair, written source/id, such as billing/7' -r
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -l right -d 'The other record of the pair, such as crm/C-12' -r
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -l note -d 'Why, kept with the decision in the decisions file of the domain' -r
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from reject" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from help" -f -a "list" -d 'List the pairs waiting for review, with the values of both records'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from help" -f -a "accept" -d 'Accept a pair: its two records go in the same golden record on the next run, whatever the rules say'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from help" -f -a "reject" -d 'Reject a pair: its two records never go in the same golden record, not even through other records, whatever the rules say'
complete -c fita -n "__fish_fita_using_subcommand review; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c fita -n "__fish_fita_using_subcommand export" -l format -d 'Data format' -r -f -a "csv\t'One row per golden record, one column per attribute'
json\t'Every golden record with members, links and provenance of each value'
jsonl\t'Like json, one golden record per line'
parquet\t'One row per golden record and one column per attribute, in Parquet'
xlsx\t'An Excel workbook with golden records, members, review and about sheets'
dbt\t'The tables the fita-dbt package reads, in a folder'"
complete -c fita -n "__fish_fita_using_subcommand export" -l out -d 'File to write; a folder for dbt. Without it csv, json and jsonl go to stdout' -r -F
complete -c fita -n "__fish_fita_using_subcommand export" -l include -d 'Also write these. Repeat it for more. csv, json and jsonl always have members and links, and json and jsonl provenance; parquet and xlsx write each one as another file or sheet' -r -f -a "derived\t'Derived attributes such as legal_name.core, after the declared ones, in csv, json and jsonl. parquet, xlsx and dbt always have them'
members\t'The source records of each golden record'
links\t'The links that joined them, with their rule'
provenance\t'Where each value comes from and the strategy that chose it'"
complete -c fita -n "__fish_fita_using_subcommand export" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand export" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand export" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand export" -l mask-personal -d 'Mask the values of personal attributes, such as a***@e***.example, to share the file'
complete -c fita -n "__fish_fita_using_subcommand export" -l csv -d 'With --format dbt, also write each table as CSV, to load it into a database'
complete -c fita -n "__fish_fita_using_subcommand export" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand export" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand explain" -l left -d 'One record of a pair, as source/id' -r
complete -c fita -n "__fish_fita_using_subcommand explain" -l right -d 'The other record of the pair, as source/id' -r
complete -c fita -n "__fish_fita_using_subcommand explain" -l record -d 'One record, as source/id' -r
complete -c fita -n "__fish_fita_using_subcommand explain" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand explain" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand explain" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand explain" -l mask-personal -d 'Mask the values of personal attributes, to share the explanation'
complete -c fita -n "__fish_fita_using_subcommand explain" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand explain" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l out -d 'HTML file to write. By default .fita/<domain>/report.html' -r -F
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l json -d 'Also write the diagnosis as JSON to this file' -r -F
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l fail-on -d 'Exit with status 3 when there is a finding of this severity or a worse one. For data checks in CI' -r -f -a "critical\t'Critical findings'
warning\t'Critical findings and warnings'"
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l lang -d 'Language of the report. By default Spanish when LANG starts with es, else English' -r -f -a "en\t'English'
es\t'Spanish'"
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l top -d 'Examples kept per finding' -r
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l open -d 'Open the report in the browser'
complete -c fita -n "__fish_fita_using_subcommand diagnose" -l mask-personal -d 'Mask personal values everywhere in the report, to share it'
complete -c fita -n "__fish_fita_using_subcommand diagnose" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand diagnose" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand mcp" -l domain -d 'Serve only this domain; repeat it for more. All by default' -r
complete -c fita -n "__fish_fita_using_subcommand mcp" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand mcp" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand mcp" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand mcp" -l allow-personal -d 'Send values of personal attributes as they are, not masked'
complete -c fita -n "__fish_fita_using_subcommand mcp" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand mcp" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -f -a "grant" -d 'Print the SQL that creates a read-only database role for fita. fita does not run it'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -f -a "add" -d 'Add a source from a file or a PostgreSQL URL, with a suggested mapping'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -f -a "list" -d 'List the sources of the project, with what their last run read'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -f -a "test" -d 'Read the first rows of a source and show what normalization makes of them, without writing anything'
complete -c fita -n "__fish_fita_using_subcommand sources; and not __fish_seen_subcommand_from grant add list test help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l engine -d 'Database engine' -r -f -a "postgres\t'PostgreSQL'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l role -d 'Name of the role to create, such as fita_reader' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l database -d 'Database the role connects to. Without it, the one the SQL runs in' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l schema -d 'Schema whose tables the role reads, public by default. Repeat it for several' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l table -d 'Table the role reads, as table or schema.table. Repeat it for several. Without it, every table of the schemas' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from grant" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l name -d 'Name of the source. The file name or table in snake_case when left out' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l domain -d 'Domain of the source. The only domain when left out; a new name creates the domain' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l key -d 'Column with the id of each record, instead of the suggested one' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l sheet -d 'Sheet of a workbook to read. The first sheet with data when left out' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l no-copy -d 'Read the file where it is instead of copying it into data/'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -l yes -d 'Use the suggested mapping without asking'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from add" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from list" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from list" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from list" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from list" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from list" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -l rows -d 'Rows to read' -r
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -l show-personal -d 'Show personal values as they are, not masked'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from test" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from help" -f -a "grant" -d 'Print the SQL that creates a read-only database role for fita. fita does not run it'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from help" -f -a "add" -d 'Add a source from a file or a PostgreSQL URL, with a suggested mapping'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from help" -f -a "list" -d 'List the sources of the project, with what their last run read'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from help" -f -a "test" -d 'Read the first rows of a source and show what normalization makes of them, without writing anything'
complete -c fita -n "__fish_fita_using_subcommand sources; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c fita -n "__fish_fita_using_subcommand schema" -l out -d 'Folder to write the schemas to, one file per kind of project file' -r -F
complete -c fita -n "__fish_fita_using_subcommand schema" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand schema" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand schema" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand schema" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand schema" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand completions" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand completions" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand completions" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand completions" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand completions" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand version" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand version" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand version" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand version" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand version" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand docs-cli" -l out -d 'Folder to write the Markdown files to' -r -F
complete -c fita -n "__fish_fita_using_subcommand docs-cli" -l project -d 'Project folder. Without it, the current folder if it has a fita.yaml' -r -F
complete -c fita -n "__fish_fita_using_subcommand docs-cli" -l output -d 'Format of the messages printed by the command' -r -f -a "text\t'Plain text for people'
json\t'One JSON document for scripts'"
complete -c fita -n "__fish_fita_using_subcommand docs-cli" -l color -d 'When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto' -r -f -a "auto\t'When the output is a terminal'
always\t'Always'
never\t'Never'"
complete -c fita -n "__fish_fita_using_subcommand docs-cli" -s q -l quiet -d 'No progress or informative messages on stderr. Errors still show'
complete -c fita -n "__fish_fita_using_subcommand docs-cli" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "init" -d 'Create a new project folder'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "validate" -d 'Check that a project is valid without running it'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "run" -d 'Read, normalize, match and build golden records for one domain'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "review" -d 'Review the pairs the rules left for a person, one at a time, or list, accept and reject them'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "export" -d 'Write the golden records of a domain as CSV, JSON, Parquet, Excel or tables for dbt'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "explain" -d 'Explain a golden record, a pair of records or one record, from the last run'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "diagnose" -d 'Write a data quality report of the last run: duplicates, shared bank accounts, filler tax ids, empty fields and more'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "mcp" -d 'Serve the golden records of the project to AI agents over MCP (stdio, read only)'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "sources" -d 'Work with the sources of a project'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "schema" -d 'Write the JSON Schema of every kind of project file'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "completions" -d 'Print the shell completion script of fita'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "version" -d 'Print the version of fita, its build and its bundled packs'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "docs-cli" -d 'Write the reference of every command as Markdown, one file each'
complete -c fita -n "__fish_fita_using_subcommand help; and not __fish_seen_subcommand_from init validate run review export explain diagnose mcp sources schema completions version docs-cli help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from review" -f -a "list" -d 'List the pairs waiting for review, with the values of both records'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from review" -f -a "accept" -d 'Accept a pair: its two records go in the same golden record on the next run, whatever the rules say'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from review" -f -a "reject" -d 'Reject a pair: its two records never go in the same golden record, not even through other records, whatever the rules say'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from sources" -f -a "grant" -d 'Print the SQL that creates a read-only database role for fita. fita does not run it'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from sources" -f -a "add" -d 'Add a source from a file or a PostgreSQL URL, with a suggested mapping'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from sources" -f -a "list" -d 'List the sources of the project, with what their last run read'
complete -c fita -n "__fish_fita_using_subcommand help; and __fish_seen_subcommand_from sources" -f -a "test" -d 'Read the first rows of a source and show what normalization makes of them, without writing anything'
