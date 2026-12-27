# Starts the Chrysalis worker on a Windows computer.
#
# The token (the same one the web server sends) is read from .worker-token-local next
# to this script. The address to listen on comes from -Bind or .worker-bind-local, for
# example 192.168.1.20:8080. Both files are git-ignored. Without an address the worker
# only answers on this computer.
param([string]$Bind)
$ErrorActionPreference = "Stop"
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$bindFile = Join-Path $dir ".worker-bind-local"
if (-not $Bind -and (Test-Path $bindFile)) { $Bind = (Get-Content $bindFile -Raw).Trim() }
if (-not $Bind) { $Bind = "127.0.0.1:8080" }
$env:WORKER_TOKEN = (Get-Content (Join-Path $dir ".worker-token-local") -Raw).Trim()
& (Join-Path $dir "target\release\vert-worker.exe") serve --bind $Bind
