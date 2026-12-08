
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$folder = Join-Path $env:LOCALAPPDATA 'ViceTrack/imagens'
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$names = @(
    'just-like-paradise.jpg'
    'paradise-lost.jpg'
    't-s-ass-drug-money.jpg'
    'vice-city-baby.jpg'
    'top-of-the-world-ma.jpg'
    'you-gotta-know-when-to-get-off.jpg'
    'trust.jpg'
    'break-the-bank.jpg'
    'family-matters.jpg'
    'dwnfall.jpg'
    'hi-jacked.jpg'
    'snow-storm.jpg'
    'a-long-road.jpg'
    'cunning-stunts.jpg'
    'master-of-none.jpg'
    'the-shootist.jpg'
    'top-fun.jpg'
    'earn-cash-not-kudos.jpg'
    'baited-my-tackle.jpg'
    'stick-fiddler.jpg'
    'road-to-rehabilitation.jpg'
    'this-was-no-boat-accident.jpg'
    'the-lone-rider.jpg'
    'strangers-freaks.jpg'
    'supply-demand.jpg'
    'spin-on-this.jpg'
    'positive-mental-attitude.jpg'
    'fair-game.jpg'
    'don-t-touch-my-deck.jpg'
    'you-wainker.jpg'
    'one-last-thing.jpg'
    'hot-together.jpg'
    'retail-therapy.jpg'
    'whip-it-good.jpg'
    'gunslinger.jpg'
    'catch-me-if-you-can.jpg'
    'challenging-tank.jpg'
    'sneakthief.jpg'
    'maximum-withdrawal.jpg'
    'a-classic-blitz-play.jpg'
    'the-goodtime-state.jpg'
    'pest-control.jpg'
    'in-the-beginning.jpg'
    'capital-offense.jpg'
    'let-s-go-bowling.jpg'
    'personal-best.jpg'
    'actions-speak-louder.jpg'
    'bad-luck-i-guess.jpg'
    'the-truth-is-out-there.jpg'
    'ten-pin.jpg'
    'dime-on-the-dollar.jpg'
    'treat-yo-self.jpg'
    'little-boxes.jpg'
    'on-the-spot.jpg'
    'vice-got-a-price.jpg'
)
$client = [Net.Http.HttpClient]::new()
$client.Timeout = [TimeSpan]::FromSeconds(25)
try {
    $jobs = for ($index = 0; $index -lt $names.Count; $index++) {
        $file = Join-Path $folder ('{0}.jpg' -f ($index + 1))
        if (!(Test-Path -LiteralPath $file -PathType Leaf)) {
            $url = 'https://www.gtabase.com/images/gta-6/achievements/' + $names[$index]
            [pscustomobject]@{ File = $file; Request = $client.GetByteArrayAsync($url) }
        }
    }
    $failures = @()
    foreach ($job in $jobs) {
        try {
            $bytes = $job.Request.GetAwaiter().GetResult()
            if ($bytes.Length -lt 200 -or $bytes.Length -gt 3000000 -or $bytes[0] -ne 255 -or $bytes[1] -ne 216) {
                throw 'JPEG invalido'
            }
            $temporary = $job.File + '.tmp'
            [IO.File]::WriteAllBytes($temporary, $bytes)
            Move-Item -LiteralPath $temporary -Destination $job.File -Force
        } catch {
            $failures += $job.File
            Write-Warning "$($job.File): $($_.Exception.Message)"
        }
    }
    if ($failures.Count -ne 0) { throw "Falha ao baixar $($failures.Count) imagens." }
    Write-Output "Miniaturas em $folder"
} finally {
    $client.Dispose()
}
