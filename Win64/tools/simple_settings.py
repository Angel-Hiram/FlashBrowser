"""Tailor the visible Chromium 87 Settings sections and their navigation."""
import re
import json

def sub(text, pattern, replacement=""):
    result,count=re.subn(pattern,lambda _:replacement,text,flags=re.S)
    if count!=1:
        raise RuntimeError((pattern,count))
    return result

def simplify(main,lazy,router):
    for name,path in [('people','people'),('autofill','autofill'),('safetyCheck','safetyCheck'),('defaultBrowser','defaultBrowser'),('onStartup','onStartup'),('a11y','accessibility'),('reset','reset')]:
        main=sub(main,re.escape('<template is="dom-if" if="[[showPage_(pageVisibility.'+name+')]]"')+r'.*?</template>')
        main=sub(main,r'<a [^>]*href="/'+path+r'"[^>]*>.*?</a>')
    main=sub(main,r'<template is="dom-if" if="\[\[showResetProfileBanner_\]\]".*?</template>')
    main=sub(main,r'<div class="settings-row continuation" id="themeRow".*?</template>\s*</div>')
    main=sub(main,r'<cr-link-row class="hr" id="help" .*?</cr-link-row>')
    lazy=sub(lazy,r'<settings-toggle-button pref="\{\{prefs.background_mode.enabled\}\}".*?</settings-toggle-button>')
    lazy=sub(lazy,r'<div id="proxy" class="cr-row".*?</extension-controlled-indicator>\s*</div>\s*</template>')
    lazy=lazy.replace('id="hardwareAcceleration" class="hr"','id="hardwareAcceleration"')
    # Preserve route objects used as dependencies by other WebUI components.
    # Reject deep links and redirect programmatic navigation to the main page.
    paths=['/people','/syncSetup','/syncSetup/advanced','/importData','/autofill','/passwords','/passwords/check','/passwords/device','/payments','/addresses','/safetyCheck','/defaultBrowser','/onStartup','/startupPages','/accessibility','/captions','/reset','/resetProfileSettings','/triggeredResetProfileSettings']
    anchor='const matchingKey=Object.keys(this.routes_)'
    router=sub(router,re.escape(anchor),'if(removedPages.has(canonicalPath))return null;'+anchor)
    anchor='if(route===this.routes_.ADVANCED)'
    router=sub(router,re.escape(anchor),'if(removedPages.has(route.path)||route===this.routes_.ADVANCED)')
    return flatten(main),lazy,'const removedPages=new Set('+json.dumps(paths)+');'+router

def flatten(main):
    # Keep the lazy settings components, section IDs and deep links in place.
    # Put every link directly in the top selector, including the drawer menu.
    main=sub(main,r'<cr-button id="advancedButton".*?<iron-selector id="subMenu"[^>]*>')
    main=sub(main,r'</iron-selector>\s*</iron-collapse>\s*<div id="menuSeparator"', '<div id="menuSeparator"')
    main=sub(main,re.escape('this.$.topMenu.selected=this.$.subMenu.selected=url'), 'this.$.topMenu.selected=url')
    main=sub(main,r'<template is="dom-if" if="\[\[showAdvancedToggle_\(.*?</template>')
    main=sub(main,'advancedOpenedInMain_:{type:Boolean,value:false,','advancedOpenedInMain_:{type:Boolean,value:true,')
    return main
