# Push FAR SHORE to GitHub using a Personal Access Token
# Token is read from input and never written to disk.
Set-Location $PSScriptRoot

$token = Read-Host "Paste your GitHub Personal Access Token (input hidden)" -AsSecureString
$bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($token)
$plain = [System.Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
[System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)

$url = "https://x-access-token:$plain@github.com/infinitecreater/far-shore.git"

Write-Host "Pushing to GitHub..."
git push -u $url main
if ($LASTEXITCODE -eq 0) {
    Write-Host "Push succeeded."
} else {
    Write-Host "Push failed. Check the token and repository."
}

$plain = $null
